Below is a concrete $\mathrm{Cl}(3,0,1)$ formulation for the field program, a scale-free segmentation and hierarchy extraction algorithm for ~500k surfels, the invariant suite / minimal gating set, and expected failure modes. All basis and sign conventions match [pga.rs](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/rheo-algebra/src/pga.rs#L251-L304) ($e_1^2=e_2^2=e_3^2=+1$, $e_0^2=0$, translator $T = 1 - \tfrac{1}{2}e_0\mathbf{t}$, Plücker line $L = \mathbf{d} + e_0\mathbf{m}$).

---

## 1. $\mathrm{Cl}(3,0,1)$ Formulation of a Field Program

### 1.1 Algebraic Objects & Blade Construction from Surfel Fits

- **Normalized boundary plane (grade-1 blade):** $\mathbf{n}\cdot\mathbf{x} + d = 0$ with $\|\mathbf{n}\|=1$:
  $$\mathbf{p} = n_1 e_1 + n_2 e_2 + n_3 e_3 + d e_0 \in \mathrm{Cl}^1(3,0,1), \qquad \mathbf{p}^2 = \|\mathbf{p}\|_{\text{bulk}}^2 = 1$$
- **Unit Euclidean point (grade-3 blade):**
  $$X(\mathbf{x}) = (e_1 - x_1 e_0)\wedge(e_2 - x_2 e_0)\wedge(e_3 - x_3 e_0) = e_{123} - x_1 e_{023} + x_2 e_{013} - x_3 e_{012}$$
- **Signed incidence:** with pseudoscalar $I = e_{0123}$,
  $$\mathrm{sd}(\mathbf{p}, \mathbf{x}) = (\mathbf{p} \wedge X(\mathbf{x})) I^{-1} = \mathbf{n}\cdot\mathbf{x} + d$$
- **Convex region (cell / room / bay / alcove):** a half-space intersection of inward-oriented blades, requiring no axis alignment:
  $$R_\alpha = \bigl\{ X \;\big|\; (\mathbf{p}_i \wedge X)I^{-1} \ge 0 \;\;\forall \mathbf{p}_i \in \partial R_\alpha \bigr\}$$

**Blade fit from a weighted surfel cluster $\{(\mathbf{x}_k, \hat{\mathbf{u}}_k, w_k)\}_{k=1}^N$:**
Each surfel defines both a point $X_k$ and a local tangent blade $\mathbf{p}_k = \hat{\mathbf{u}}_k - (\hat{\mathbf{u}}_k\cdot\mathbf{x}_k)e_0$. Minimize the combined incidence + tangent-alignment objective over $\|\mathbf{n}\|=1$ via Huber-IRLS (scale $\hat{\sigma}_0$ derived from the support, §2.1):
$$\bar{\mathbf{x}} = \frac{\sum_k w_k \mathbf{x}_k}{W}, \quad \Sigma_{\text{pos}} = \frac{1}{W}\sum_k w_k(\mathbf{x}_k-\bar{\mathbf{x}})(\mathbf{x}_k-\bar{\mathbf{x}})^\top, \quad M_{\text{norm}} = \frac{1}{W}\sum_k w_k \hat{\mathbf{u}}_k\hat{\mathbf{u}}_k^\top$$
$$\mathbf{n} = \arg\min_{\|\mathbf{n}\|=1} \mathbf{n}^\top \bigl(\Sigma_{\text{pos}} + \Delta_0^2(I_3 - M_{\text{norm}})\bigr)\mathbf{n}, \qquad d = -\mathbf{n}\cdot\bar{\mathbf{x}}$$
where $\Delta_0 = \texttt{ObservedField.cell}$ ([play.rs](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/dzog-play/src/play.rs#L486)) matches the units of $\Sigma_{\text{pos}}$ without introducing a magic constant: on wide faces ($\lambda_2 \gg \Delta_0^2$) positions dominate; on narrow jambs/rims ($\lambda_2 \sim \Delta_0^2$) normals break the cylindrical ambiguity.

**Orientation & two-sidedness test (Kauffman distinction $[A,B]$):**
Let $s_+ = \frac{1}{W}\sum_k w_k(\mathbf{n}\cdot\hat{\mathbf{u}}_k)$ and $s_{\text{abs}} = \frac{1}{W}\sum_k w_k|\mathbf{n}\cdot\hat{\mathbf{u}}_k|$.
- If $|s_+| > 0.5\,s_{\text{abs}}$: one-sided enclosure blade, oriented by $\mathrm{sgn}(s_+)$ (cross-checked by fit-camera side $\sum_c (\mathbf{p}\wedge X_c)I^{-1} > 0$).
- If $|s_+| \le 0.5\,s_{\text{abs}}$ while $s_{\text{abs}} > 0.7$: **bimodal two-sided partition blade** $[A,B]$ observed from both sides.

**Tangent-space blade covariance (3×3):** at the centroid $\bar{\mathbf{x}}$ with in-plane eigenbasis $(\mathbf{e}_u, \mathbf{e}_v)$ and eigenvalues $(\lambda_u, \lambda_v)$, using *effective* independent sample count $N_{\text{eff}}$ (see §4.2, never raw surfel count):
$$\Sigma_{\mathbf{p}} = \frac{\hat{\sigma}_\perp^2}{N_{\text{eff}}}\,\mathrm{diag}\!\left(\lambda_u^{-1},\;\lambda_v^{-1},\;1\right) \quad \text{in } (\delta\theta_u, \delta\theta_v, \delta d)$$

---

### 1.2 Pair Relations & the Plane–Region Groupoid $\mathcal{G}$

For any two normalized blades $\mathbf{p}_i, \mathbf{p}_j$, their **geometric product** decomposes every Euclidean relation in one expression:
$$\mathbf{p}_j \mathbf{p}_i = \underbrace{\mathbf{n}_j \cdot \mathbf{n}_i}_{\text{grade } 0\;=\;\cos\theta_{ij}} + \underbrace{\mathbf{n}_j \wedge \mathbf{n}_i + e_0(d_j \mathbf{n}_i - d_i \mathbf{n}_j)}_{\text{grade } 2\;=\;\mathbf{p}_j \wedge \mathbf{p}_i}$$
Notice that for any $\mathbf{c}\in\mathbf{p}_i\cap\mathbf{p}_j$, $\mathbf{c}\times(\mathbf{n}_j\times\mathbf{n}_i) = d_j\mathbf{n}_i - d_i\mathbf{n}_j$, so $\mathbf{p}_j\wedge\mathbf{p}_i$ is bit-for-bit the Plücker bivector of `Pga3::from_line` ([pga.rs](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/rheo-algebra/src/pga.rs#L284-L295)).

From $\mathbf{p}_j\mathbf{p}_i$, every pair defines a **groupoid morphism** $g_{i\to j} \in \mathrm{Pin}(3,0,1)$ satisfying $g_{i\to j}[\mathbf{p}_i] = \mathbf{p}_j$ (where $M[\mathbf{q}] = M\mathbf{q}\tilde{M}$ for even motors and $F[\mathbf{q}] = -F\mathbf{q}\tilde{F}$ for odd flectors):

1. **Non-antiparallel ($\mathbf{p}_j \cdot \mathbf{p}_i > -1 + \epsilon$): principal motor**
   $$M_{i\to j} = \sqrt{\mathbf{p}_j \mathbf{p}_i} = \frac{1 + \mathbf{p}_j \mathbf{p}_i}{\sqrt{2(1 + \mathbf{p}_j \cdot \mathbf{p}_i)}} = \exp(B_{i\to j})$$
   - **Intersecting ($\|\mathbf{p}_j\wedge\mathbf{p}_i\|_{\text{bulk}} = \sin\theta_{ij} > 0$):** pure rotation about the finite meet line $\hat{L}_{ij} = \frac{\mathbf{p}_j\wedge\mathbf{p}_i}{\sin\theta_{ij}}$, with generator $B_{i\to j} = \frac{\theta_{ij}}{2}\hat{L}_{ij}$. Orthogonality is $\mathbf{p}_j\cdot\mathbf{p}_i = 0$ (tested via propagated $\sigma_{\theta,ij}$, replacing the fixed cosines in [rheo-relations/src/lib.rs](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/rheo-relations/src/lib.rs#L32-L41)).
   - **Parallel same-side ($\mathbf{n}_j = \mathbf{n}_i$):** the exact same formula reduces without branching to the translator
     $$M_{i\to j} = 1 - \frac{\Delta_{ij}}{2}\,e_0\mathbf{n}_i, \qquad \Delta_{ij} = d_i - d_j, \qquad B_{i\to j} = -\frac{\Delta_{ij}}{2}e_0\mathbf{n}_i$$
2. **Antiparallel opposing enclosure walls ($\mathbf{n}_j = -\mathbf{n}_i$, $\mathbf{p}_j\cdot\mathbf{p}_i = -1$):**
   - **Span (signed interior distance):** $W_{ij} = \|\mathbf{p}_j \wedge \mathbf{p}_i\|_\infty = d_i + d_j$.
   - **Midplane reflection (odd Pin morphism):**
     $$F_{ij} = \mathbf{m}_{ij} = \frac{\mathbf{p}_i - \mathbf{p}_j}{\|\mathbf{p}_i - \mathbf{p}_j\|_{\text{bulk}}} = \mathbf{n}_i + \frac{d_i - d_j}{2}e_0, \qquad -F_{ij}\mathbf{p}_i F_{ij} = \mathbf{p}_j$$
   - **Span translator generator:** flipping $\mathbf{p}_j \mapsto -\mathbf{p}_j$ gives $B_{i\to(-j)} = -\frac{W_{ij}}{2}e_0\mathbf{n}_i$.
3. **Repetition / Bay / Stair / Arch endomorphisms:** a cyclic sub-groupoid generated by one motor $M_{\text{rep}} = \exp(B_{\text{rep}})$ such that $\mathbf{p}_{k+1} \approx M_{\text{rep}}\mathbf{p}_k\tilde{M}_{\text{rep}}$:
   - Bays/ribs: pure translation $B_{\text{rep}} = -\frac{\tau}{2}e_0\mathbf{t}$.
   - Stairs/terraces: oblique translation $B_{\text{rep}} = -\frac{1}{2}e_0(\Delta_h\mathbf{t} + \Delta_v\mathbf{g})$.
   - Arches/colonnades: pure rotation $B_{\text{rep}} = \frac{\Delta\phi}{2}\hat{L}_{\text{axis}}$.
4. **Contact & Aperture morphisms $C_{\alpha\beta}$:** between regions $R_\alpha, R_\beta$ sharing blade $\mathbf{p}_i$ (with opposite signs), carrying the 2D face polygon $\Omega_{\alpha\beta} \subset \ker(\mathbf{p}_i)$ bounded by meet lines $L_k = \mathbf{p}_i\wedge\mathbf{q}_k$ and Kauffman transmission $T_{AB}\in[0,1]$ ($T=0$ solid, $T=1$ portal/aperture, $0<T<1$ slatted/glass).
5. **Flat Holonomy (Closure Law):** for every closed cycle $i_1\to i_2\to\dots\to i_k\to i_1$ in $\mathcal{G}$, Euclidean realizability requires
   $$H_{\text{cycle}} = g_{i_k\to i_1}\cdots g_{i_2\to i_3}g_{i_1\to i_2} = \pm 1$$

---

### 1.3 The Field Program $\mathcal{P}$, Generative Pair $(\mathrm{Split}, \mathrm{Bind})$, and Unfold Operator

**Scale automorphism:** uniform scaling $\mathbf{x}\mapsto\lambda\mathbf{x}$ is the $\mathrm{Cl}(3,0,1)$ automorphism
$$\mathcal{D}_\lambda(e_k) = e_k\;(k=1,2,3), \qquad \mathcal{D}_\lambda(e_0) = \lambda e_0$$
which maps $\mathbf{p} = \mathbf{n}+d e_0 \mapsto \mathbf{n}+(\lambda d)e_0$ and $X(\mathbf{x})\mapsto X(\lambda\mathbf{x})$, leaving all dihedral angles, incidences, and ratios strictly invariant.

**Definition of the Field Program $\mathcal{P}$** (replacing the JSON box prototype in [field_program.rs](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/rheo-dzog/src/field_program.rs#L14-L25)):
$$\mathcal{P} = \bigl(\mathcal{G}_{\text{rel}},\; \mathcal{H}_{\text{split}},\; \mathcal{F}_{\text{bind}},\; \mathcal{L}_{\text{emit}},\; \mathcal{O}_{\text{obs}}\bigr)$$
- $\mathcal{G}_{\text{rel}}$: dimensionless relation groupoid — gravity-coupled plane classes ($\mathbf{p}_i\cdot\mathbf{g}$), dihedral angle grammar $\{\theta_{ij}\}$, log-proportion distributions $\log(W_a/H)$ anchored to characteristic height $H$ (or observer eye height $h_{\text{eye}}$), and observed discrete symmetry subgroup $\Gamma \le \mathrm{Pin}(3,0,1)_{\mathbf{g}}$ preserving $\mathbf{g}$.
- $\mathcal{H}_{\text{split}}$: empirical split-hierarchy productions extracted from the support — dimensionless split fractions $t\in(0,1)$, repetition pitch ratios $\rho = \hat{\tau}/H$, aperture bounds $(u_0/L_u, u_1/L_u, v_0/L_v, v_1/L_v)$, reveal depth ratios $\delta/W_{\text{ap}}$, and trim ratios $w_{\text{trim}}/H$.
- $\mathcal{F}_{\text{bind}}$: appearance fiber `(reflectance_OKLab, accent, MaterialForm, roughness, T_AB)` conditioned on **algebraic plane class** $(\mathrm{class}(\mathbf{p}\cdot\mathbf{g}),\; \mathrm{sidedness},\; \text{hierarchy depth},\; T_{AB})$ — never axis index `thin == 0/1/2` ([field_program.rs](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/rheo-dzog/src/field_program.rs#L156-L171)).
- $\mathcal{L}_{\text{emit}}$: emitter chroma $\hat{\mathbf{c}}_L$, directional share, and emitter coordinates in **region barycentric coordinates** $\beta_i = \frac{(\mathbf{p}_i\wedge X_L)I^{-1}}{W_i}\in(0,1)$, with illuminance-preserving law $(I, r) \propto (L^2, L)$.
- $\mathcal{O}_{\text{obs}}$: observer idempotent $(h_{\text{eye}}/H,\; \text{pitch},\; \text{fov}_y,\; r_{\text{body}})$.

**The Geodesic Split Operator (one law for walls, bays, apertures, ribs, and vaults):**
Given two parent blades $\mathbf{p}_a, \mathbf{p}_b$ with $\sigma = \mathrm{sgn}(\mathbf{p}_a\cdot\mathbf{p}_b)\in\{+1,-1\}$ (taking $+1$ if orthogonal), let $B_{ab} = \log\sqrt{(\sigma\mathbf{p}_b)\mathbf{p}_a}$. For any dimensionless split fraction $t\in(0,1)$ sampled from $\mathcal{H}_{\text{split}}$:
$$\mathbf{s}_{ab}(t) = \exp(t B_{ab})\,\mathbf{p}_a\,\exp(-t B_{ab})$$
- Between opposing walls $\mathbf{p}_a, \mathbf{p}_b$: $\mathbf{s}_{ab}(t)$ is the exact parallel cutting plane at fraction $t$ across span $W_{ab}$ (and a bay train is the orbit $\mathbf{s}_k = M_{\text{bay}}^k\mathbf{p}_a\tilde{M}_{\text{bay}}^k$ with $M_{\text{bay}} = \exp(\rho B_{ab})$).
- Between intersecting planes: $\mathbf{s}_{ab}(t)$ is a radial rib/arch blade through their exact meet line $\hat{L}_{ab}$ at angle $t\theta_{ab}$.
- **Exact $\mathrm{Sim}(3)$ equivariance:** $G[\mathbf{s}_{ab}(t)] = \mathbf{s}_{G[\mathbf{p}_a], G[\mathbf{p}_b]}(t)$ and $\mathcal{D}_\lambda(\mathbf{s}_{ab}(t)) = \mathbf{s}_{\mathcal{D}_\lambda(\mathbf{p}_a), \mathcal{D}_\lambda(\mathbf{p}_b)}(t)$.

**The Generative Pair on a Region–Plane Complex $\mathcal{K} = (\{R_\alpha\}, \{\mathbf{p}_i\}, \{C_{\alpha\beta}\}, \{\mu_i\})$:**
1. **$\mathrm{Split}_{\text{vol}}(R, \mathbf{s}, T_{+-})$:** replaces $R$ with $R_+ = R\cup\{+\mathbf{s}\}$, $R_- = R\cup\{-\mathbf{s}\}$ (accepted iff both have interior clearance $> r_{\text{body}}$) and registers contact morphism $C_{R_+ R_-} = (\mathbf{s}, \Omega_{+-}, T_{+-})$.
2. **$\mathrm{Split}_{\text{face}}(\Omega\subset\mathbf{p}, \{\mathbf{q}_m\}, \delta)$:** partitions face $\Omega$ along meet lines $L_m = \mathbf{p}\wedge\mathbf{q}_m$ (with optional reveal offset $\mathbf{p}' = T(\delta\mathbf{n}_{\mathbf{p}})[\mathbf{p}]$ for alcoves/rims/frames, where jamb blades $\mathbf{q}_m$ span $[0, \delta]$).
3. **$\mathrm{Bind}(\Omega, \mu)$:** samples $\mu \sim \mathcal{F}_{\text{bind}}(\mathrm{class}(\Omega))$ and marks provenance `inferred-from-field`.

**The Unfold Operator $\mathcal{U}(\mathcal{P}, \text{seed}, N_{\text{rooms}})$:**
1. **Instantiate root region $R_0$:** sample a gravity-aligned base height $H_0$ (from $\mathcal{O}_{\text{obs}}$ gauge), sample enclosing wall blades from $\mathcal{G}_{\text{rel}}$'s dihedral/log-proportion envelope, apply a symmetry element $G_0 \in \Gamma$ (conjugating **all** blades, lights $G_0[X_L]$, and observer $G_0[X_{\text{cam}}]$ by the *same* Pin element — note that [field_program.rs](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/rheo-dzog/src/field_program.rs#L184-L186) swaps `width`/`depth` without transforming light offsets at [lines 296-300](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/rheo-dzog/src/field_program.rs#L296-L300), which can place lights outside the room; joint $G_0$ conjugation eliminates that class of bug by construction).
2. **Hierarchical Split:** recursively apply $\mathrm{Split}_{\text{vol}}$ (interior partitions/alcoves) and $\mathrm{Split}_{\text{face}}$ (apertures, periodic bays via $M_{\text{rep}}^k$, trim bands along macro meet lines $\mathbf{p}_i\wedge\mathbf{p}_j$, and reveal offsets $\delta$) using **only** dimensionless parameters drawn from $\mathcal{H}_{\text{split}}$ (replacing the hardcoded golden cut and empty apertures of [field_program.rs](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/rheo-dzog/src/field_program.rs#L237-L318)).
3. **Groupoid Gluing ($\mathrm{Extend}$, for endless multi-region unfold):** select an open portal face $\Omega_{\text{exit}} \subset \mathbf{p}_{\text{exit}}$ of region $R_\alpha$ with clearance $\ge (2r_{\text{body}}, h_{\text{body}})$. Sample a candidate region $R_{\text{new}}$ from $\mathcal{P}$ and compute the unique gravity-preserving gluing morphism $G_{\text{glue}} \in \mathrm{Pin}(3,0,1)_{\mathbf{g}}$ such that:
   $$G_{\text{glue}}[\mathbf{p}_{\text{entry}}^{\text{new}}] = -\mathbf{p}_{\text{exit}}^{\alpha}, \qquad G_{\text{glue}}[\Omega_{\text{entry}}^{\text{new}}] = \Omega_{\text{exit}}^{\alpha}$$
   Verify interior disjointness against all existing regions via half-space LP feasibility. If $R_{\text{new}}$'s outer blade lands within $2\delta_{\text{wall}}$ of an existing parallel blade of $R_\beta$ with opposing normal, close the loop by opening a shared contact portal $C_{R_{\text{new}} R_\beta}$ (preserving exact flat holonomy $H = \pm 1$).
4. **Bind & Light:** run $\mathrm{Bind}$ on every face from its algebraic class fiber; place emitters via barycentric coordinates $\beta_i$ scaled by $(I, r) \propto (L^2, L)$; emit regions/planes/apertures/lights into one `HolonComplex`.

---

### 1.4 What Is Genuinely Invariant Under the Observer

Let an observer transformation act by camera pose $C \in \mathrm{Spin}(3,0,1)$, similarity gauge $\mathcal{D}_\lambda$ ($\lambda>0$), and auto-exposure $\alpha_{\text{exp}}>0$:

| Invariant Class | Exact Mathematical Quantities | Survives |
|---|---|---|
| **Pure $\mathrm{Sim}(3)$ Geometry** | Dihedral cosines $\mathbf{p}_i\cdot\mathbf{p}_j$; ratios of parallel spans $W_a/W_b$; split fractions $t$; pitch ratios $\hat{\tau}/H$; cross-ratios; skew reciprocal ratios; contact/aperture graph topology | $C \in \mathrm{Spin}(3,0,1)$, world rigid $G$, scale $\mathcal{D}_\lambda$ |
| **Gravity-Coupled Form** | Support/cover/wall/oblique cosines $\mathbf{p}_i\cdot\mathbf{g}$; step-rise/headroom ratios; $W_\alpha/H_\alpha$, $D_\alpha/H_\alpha$ | Observer yaw & translation ($SE(2)_{\mathbf{g}}$), scale $\mathcal{D}_\lambda$ |
| **Scale-Free Photometry** | OKLab chromaticity ratios $(a,b)$ in mid-luma band $[q_{20}, q_{90}]$; luminance contrast ratio $p_{95}/p_5$; oriented structure-tensor coherence $\|\mathbf{B}\|/S$ | Pose $C$ (on Lambertian faces), scale $\mathcal{D}_\lambda$, global exposure $\alpha_{\text{exp}}$ |
| **Observer-Dependent (Quarantine!)** | **(a) Missingness/occlusion** (unseen wall vs witnessed aperture); **(b) absolute scale $\lambda$** (requires floor + $h_{\text{eye}}$ anchor); **(c) absolute radiance & view-dependent specular lobes**; **(d) sub-$2\Delta_0$ micro-trim** | **Not invariant** — must be separated via free-space ray witnesses and provenance labels (`Observed` / `Inferred` / `Unknown`) |

---

## 2. Segmenting ~500k Surfels & Extracting the Split Hierarchy (Zero Hand-Set Pitches)

Inputs from `ObservedField` ([play.rs](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/dzog-play/src/play.rs#L479-L499)): surfels $\{(\mathbf{x}_k, \hat{\mathbf{u}}_k, c_k, a_k)\}_{k=1}^N$, derived cell $\Delta_0 = \texttt{cell}$, and the 30 fit `ObservedView`s (poses + PatchMatch depth maps + RGB).

### 2.1 Concrete 5-Stage Extraction Algorithm

**Stage 0 — Support-Derived Scale & Agreement Weighting**
1. Compute local planarity scale $\hat{\sigma}_0 = \max\!\bigl(\Delta_0,\; 1.4826\,\mathrm{MAD}_{k\in\mathcal{S}_2}(|\hat{\mathbf{u}}_k\cdot(\mathbf{x}_k - \bar{\mathbf{x}}_{\text{NN}(k)})|)\bigr)$ over confirmed surfels $\mathcal{S}_2 = \{k : a_k \ge 2\}$ (spatial hash at cell $2\Delta_0$).
2. Compute empirical normal dispersion $\hat{\sigma}_\theta = \mathrm{median}_{k\in\mathcal{S}_2}\arccos|\hat{\mathbf{u}}_k\cdot\bar{\mathbf{u}}_{\text{NN}(k)}|$.
3. Weight surfels continuously:
   $$w_k = \frac{a_k - 1 + 0.1}{c_k}\log(1 + a_k)$$
   **Seed hypotheses strictly from $\mathcal{S}_2$ ($a_k \ge 2$)** so single-view grazing depth-blocks cannot hallucinate planes; score full occupancy afterward while preserving confirmed vs unconfirmed counts.

**Stage 1 — Normal-Mode Clustering + 1D Offset Peak Extraction + View-Split MDL**
1. **Spherical mean-shift on $S^2/\{\pm 1\}$:** bin weighted normals of $\mathcal{S}_2$ onto a uniform icosahedral/Fibonacci grid (bin spacing $\max(\hat{\sigma}_\theta, 2.5^\circ)$), run mean-shift with bandwidth $h_\theta = \max(2\hat{\sigma}_\theta, 5^\circ)$ to extract orientation peaks $\{\hat{\mathbf{n}}_m\}$.
   - Compute the 2×2 tangent-plane covariance of each cluster on $S^2$: sharp isotropic peaks ($\lambda_{\max}/\lambda_{\min} < 4$) are **planar families**; elongated 1D great-circle ridges ($\lambda_{\max}/\lambda_{\min} \ge 4$) are flagged as **curved/ruled structures** (arches, columns, vaults) and fit separately as rotational motor sweeps $M(\phi) = \exp(\frac{\phi}{2}\hat{L}_{\text{axis}})$ rather than shattered into arbitrary tangent planes.
2. **1D offset KDE per planar normal family $\hat{\mathbf{n}}_m$:** project member surfels ($|\hat{\mathbf{u}}_k\cdot\hat{\mathbf{n}}_m| \ge \cos 2h_\theta$) onto $s_k = \hat{\mathbf{n}}_m\cdot\mathbf{x}_k$. Evaluate weighted 1D KDE $f_m(s)$ with bandwidth $h_s = \hat{\sigma}_0$. Extract local maxima $\{s_{m,r}\}$ whose prominence exceeds the uniform-density Poisson null over the room span.
3. **Spatial split + IRLS PGA refinement:** split each $(m,r)$ slab into 2D connected components on its tangent grid (cell $2\Delta_0$), reject 1D strips/arcs with minor in-plane std $\sqrt{\lambda_v} < 2\Delta_0$, and refine each component via §1.1 IRLS to obtain blade $\mathbf{p}_i$ and covariance $\Sigma_{\mathbf{p}_i}$.
4. **View-split held-out MDL gate:** split the 30 fit views into two interleaved folds (odd vs even poses). A candidate blade $\mathbf{p}_i$ is admitted iff (a) it reduces held-out negative log-likelihood on the even fold over the background model by more than $\frac{3}{2}\log N_{\text{eff}}$ bits, AND (b) it passes the free-space ray veto below ($< 15\%$ of fit rays passing *through* its claimed solid region to confirmed deeper surfels).

**Stage 2 — 3-State Planar Occupancy via Free-Space Ray Witness (`SOLID` / `OPEN` / `UNKNOWN`)**
For each admitted blade $\mathbf{p}_i$, quantize its tangent frame $(u,v)$ at cell $\Delta_0$ over the bounding box of its support (extended to the meet lines $\mathbf{p}_i\wedge\mathbf{p}_j$ of adjacent macro blades). For every empty cell $(u,v)$ with center $\mathbf{x}(u,v)$, project into all fit views $c$ on the front side ($(\mathbf{p}_i\wedge X_c)I^{-1} > 0$) and compare ray distance $z_{\text{plane}}$ against measured PatchMatch depth $z_{\text{obs}}$:
- **`SOLID` ($T_{AB}=0$):** cell has confirmed surfels ($|z_{\text{obs}} - z_{\text{plane}}| \le 3\hat{\sigma}_0$).
- **`OPEN` ($T_{AB}=1$, Observed Aperture):** $\ge 2$ views measure $z_{\text{obs}} > z_{\text{plane}} + 3\hat{\sigma}_0$ (rays physically traverse the plane to a deeper surface).
- **`UNKNOWN`:** every covering view is occluded in front ($z_{\text{obs}} < z_{\text{plane}} - 3\hat{\sigma}_0$) or cell is outside all fit frustums. **Never treated as an aperture.**
- **Partial / Slatted ($T_{AB}\in(0,1)$):** if a horizontal/vertical region exhibits bimodal ray traversal (fraction $f\in(0.15,0.85)$ hits $\mathbf{p}_i$ and $1-f$ traverses past it, e.g. a pergola trellis), bind $T_{AB} = 1 - f$.

**Stage 3 — Hierarchy Extraction (Shell $\to$ Apertures $\to$ Offsets/Rims/Trim $\to$ Bays/Splits)**
1. **Level 0 (Macro Shell & Partitions):** classify blades as **enclosure boundary** (no confirmed surfels deeper than $3\hat{\sigma}_0$ on the back side) vs **interior partition** (confirmed surfels or free-space witnesses on both sides). Build the half-space complex $\{R_\alpha\}$ and extract all finite meet lines $L_{ij} = \mathbf{p}_i\wedge\mathbf{p}_j$ whose segments lie within $2\Delta_0$ of both faces' supports.
2. **Level 1 (Apertures & Jambs):** on each macro blade $\mathbf{p}_i$, extract connected components of `OPEN` cells bounded on $\ge 3$ sides by `SOLID` cells (open-ended gaps are edges, not portals).
   - Match each boundary segment of an `OPEN` component against existing transverse blades $\mathbf{q}_k$ within $2\Delta_0$; matched blades supply **observed jambs and exact reveal depth** $\delta_k$ (extent of $\mathbf{q}_k$ along $-\mathbf{n}_i$).
   - Unobserved jambs are closed by 2D MDL polygon fitting along principal meet-line axes (4 blades $\to$ rectangle; 5–8 blades $\to$ chamfer/arch, no genre branch).
3. **Level 2 (Parallel Offsets: Recesses, Alcoves, Pilasters, Trim):** group every secondary blade $\mathbf{p}_j$ parallel to a macro blade $\mathbf{p}_i$ ($|\mathbf{p}_i\cdot\mathbf{p}_j| \ge \cos 2\sigma_{\theta,ij}$, offset $\delta_{ij} < \tfrac{1}{4}W_i$, overlapping $\Omega_i$):
   - Recessed ($\delta_{ij} < 0$) $\to$ child alcove/bay split anchored to $\mathbf{p}_i$ with ratio $\delta_{ij}/W_i$.
   - Protruding ($\delta_{ij} > 0$) + elongated ($L_1/L_2 > 3$) + within $2\Delta_0$ of a macro meet line $L_{ik}$ (wall–floor, wall–ceiling, or aperture rim) $\to$ **trim / frame rim** anchored to $L_{ik}$ with dimensionless ratios $(\delta_{ij}/H,\; w_{\text{trim}}/H)$.
4. **Level 3 (Bays & Material Splits — No Chosen Pitch):** along each macro blade's meet-line axes $(u,v)$, assemble the 1D joint profile $S_i(u) = (\bar{\delta}_i(u),\; o_i(u),\; \bar{\mathbf{c}}_i(u))$ from relief depth, aperture occupancy, and view-projected OKLab appearance:
   - **Periodic pitch:** compute normalized autocorrelation $R_i(\tau)$ over $\tau \in [3\Delta_0,\; L_u/2]$. Admit fundamental pitch $\hat{\tau}$ iff $R_i(\hat{\tau})$ exceeds the **99th percentile of 200 phase-randomized surrogates** of $S_i$ (and harmonic $2\hat{\tau}$, if in range, is a local peak). Emit generator motor $M_{\text{bay}} = \exp\bigl((\hat{\tau}/W) B_{ab}\bigr)$.
   - **Aperiodic splits (panels, signs, dado bands):** where no periodic pitch clears the null, run 1D optimal change-point segmentation (PELT with BIC penalty) on $S_i(u)$ and $S_i(v)$ to extract empirical split fractions $\{t_r\}\subset(0,1)$ and bind each segment's appearance from the de-lit/observed multi-view sample.

**Stage 4 — Residual Accounting & Provenance**
Cluster unexplained surfels spatially; fit vertical cylinders where MDL beats the surface-preserving null, anchor bases to their support blade via $(\mathbf{p}_{\text{sup}}\wedge X_{\text{base}})I^{-1} = 0$, and record the unexplained surfel fraction $f_{\text{resid}}$ alongside every blade's provenance (`Observed` vs `Inferred` completion of `UNKNOWN` faces).

---

### 2.2 Measured Invariants & Minimal Gating Set

Every invariant below is **scale-free**, computed identically on the source complex $\mathcal{K}_{\text{src}}$ and any unfolded complex $\mathcal{K}_{\text{gen}}(s)$, reported as a **vector** (no scalar total) across $\ge 5$ seeds beside explicit **negative controls**:

1. **Algebraic Closure & Traversability ($I_{\text{alg}}$):**
   - Max cycle holonomy $\max_c \|H_c - (\pm 1)\|_{\text{bulk}+\infty}$.
   - Pairwise region interior overlap volume $V_{\text{ov}} / V_{\text{total}}$.
   - C-space reachability fraction over all generated regions with swept body $(r_{\text{body}}, h_{\text{body}})$.
2. **Plane-Relation Signature ($I_{\text{rel}}$):**
   - Area-weighted 1D Wasserstein-1 distance on dihedral cosines & gravity alignments:
     $$d_\theta = W_1(P_{|\mathbf{p}_i\cdot\mathbf{p}_j|}^{\text{src}}, P_{|\mathbf{p}_i\cdot\mathbf{p}_j|}^{\text{gen}}) + W_1(P_{\mathbf{p}_i\cdot\mathbf{g}}^{\text{src}}, P_{\mathbf{p}_i\cdot\mathbf{g}}^{\text{gen}})$$
   - Jensen–Shannon divergence $\mathrm{JSD}(P_{\text{edge}}^{\text{src}} \| P_{\text{edge}}^{\text{gen}})$ over edge types `{Parallel-Opposing, Parallel-Offset, Orthogonal-Meet, Oblique-Meet, Repetition, Aperture-Jamb}` weighted by shared meet-line length / area.
3. **Scale-Free Proportions & Opening Ratios ($I_{\text{prop}}$):**
   - Log-ratio Wasserstein distance $d_{\text{prop}} = W_1(\log\mathbf{r}^{\text{src}}, \log\mathbf{r}^{\text{gen}})$ over region aspects $(W/H, D/H, W/D)$, bay ratios $\hat{\tau}/H$, aperture aspects $W_{\text{ap}}/H_{\text{ap}}$, and reveal ratios $\delta/W_{\text{ap}}$.
   - Opening ratios: wall aperture share $\phi_{\text{wall}} = \sum A_{\text{ap}}/\sum A_{\text{wall}}$ and cover/sky share $\phi_{\text{cover}} = A_{\text{sky}}/A_{\text{footprint}}$.
4. **Class-Conditioned Palette & Rendered Radiance Envelope ($I_{\text{rad}}$):**
   - Sliced Wasserstein-2 in OKLab **conditioned by algebraic plane class** (support / cover / walls / trim-jambs), preventing floor↔wall swaps that trivially pass global palette distance 0.
   - Over $K$ sampled interior free-roam renders through `rheo-dzog-render`: mid-luma chromaticity $W_1((a,b)_{\text{src}}, (a,b)_{\text{gen}})$, log contrast-ratio error $\bigl|\log\frac{(p_{95}/p_5)_{\text{gen}}}{(p_{95}/p_5)_{\text{src}}}\bigr|$, and oriented structure-tensor coherence match.
5. **Anti-Copy Novelty & Multi-Seed Diversity ($I_{\text{nov}}$):**
   - $\mathrm{Pin}(3,0,1)$-quotiented structural distance $d_{\text{struct}}(\mathcal{K}_{\text{gen}}, \mathcal{K}_{\text{src}}) = \min_{G\in\mathrm{Pin}(3,0,1)} d_{\text{Chamfer}}(\partial\mathcal{K}_{\text{gen}}, G[\partial\mathcal{K}_{\text{src}}])$ normalized by $H$ — ensures the unfold does not collapse to a rigid copy or trivial mirror.

**Minimal Gating Set (5 orthogonal gates):**

| Gate | Statistic | Pass Criterion | Negative Control (Must Fail) |
|---|---|---|---|
| **G1 Closure & Playability** | Holonomy, overlap, C-space reachability | $\|H\mp 1\| < 10^{-4}$, $V_{\text{ov}} = 0$, reachability $= 1.0$, provenance `inferred-from-field` | Uncoupled box perturbation; blocked portal |
| **G2 Plane-Relation Envelope** | $(d_\theta,\; \mathrm{JSD}_{\text{edge}})$ | $d_\theta \le \max(0.05, 2\sigma_{\text{fold}})$, $\mathrm{JSD}_{\text{edge}} \le 0.10$ | Cross-family seed (e.g. Doom $45^\circ$/Quake arch vs orthogonal box) |
| **G3 Proportions & Openings** | $(d_{\text{prop}},\; |\Delta\phi_{\text{wall}}|,\; |\Delta\phi_{\text{cover}}|)$ | $d_{\text{prop}} \le \max(0.25, 2\sigma_{\text{src}})$, $|\Delta\phi_{\text{wall}}| \le 0.10$, $|\Delta\phi_{\text{cover}}| \le 0.10$ | Sealed 6-wall box on open/apertured source; $10\times$ stretched room |
| **G4 Class Appearance & Contrast** | Class-conditioned OKLab $W_2$; rendered $\bigl|\log\frac{C_{\text{gen}}}{C_{\text{src}}}\bigr|$ | Class $W_2 \le$ source holdout view-to-view $W_2$; $|\Delta\log C| \le 0.35$ | Permuted plane-class materials (wall↔floor swap); uncalibrated white light |
| **G5 Novelty & Diversity** | $\mathrm{Pin}(3,0,1)$-quotiented $d_{\text{struct}}$ across $\ge 5$ seeds | Median $d_{\text{struct}}(\text{gen}, \text{src}) > 0.15$ AND inter-seed IQR $> 0.05$ | Identity copy / pure reflection |

---

## 3. Expected Failure Modes & Mitigations

1. **Grazing PatchMatch depth blocks hallucinating oblique walls:** Weakly-observed surfaces (`agreement == 1`) form locally smooth planar streaks with large area. *Mitigation:* seed Stage 1 strictly from $\mathcal{S}_2$ ($a_k \ge 2$) and enforce the Stage 1.4 free-space ray veto (reject any candidate plane that $>15\%$ of fit camera rays traverse to deeper confirmed surfels).
2. **Correlated surfel overconfidence breaking covariance tests & MDL:** 500k surfels from 30 overlapping $240\times 135$ depth maps are strongly spatially correlated; using raw $N$ shrinks $\sigma_\theta$ to $\sim 10^{-3}\text{ deg}$ (falsely rejecting true $90^\circ$ corners) and makes MDL shatter slightly bowed walls into parallel slivers. *Mitigation:* run held-out MDL on **view-level folds** (odd vs even fit cameras), estimate $N_{\text{eff}}$ from independent view-patch cells rather than raw surfel count, and merge parallel blades closer than $2\hat{\sigma}_0$ unless split by a depth/radiance step.
3. **Curved architecture (Quake arches, vaults, columns) destabilizing plane counts:** Mean-shift either drops curved regions into residual or splits them into seed-sensitive tangent facets. *Mitigation:* detect 1D great-circle ridges on $S^2$ in Stage 1.1 and extract them as a single rotational motor generator $M(\phi) = \exp(\frac{\phi}{2}\hat{L}_{\text{axis}})$ discretized by 2D MDL.
4. **Occluded gaps misclassified as doorways/windows:** A column or crate in front of a wall leaves a surfel hole on the wall plane; naive 2D hole detection carves a fake portal. *Mitigation:* Stage 2's 3-state `SOLID`/`OPEN`/`UNKNOWN` classifier — only cells with $\ge 2$ fit rays observing deeper depth behind $\mathbf{p}_i$ become `OPEN` apertures; `UNKNOWN` patches close by relation completion.
5. **Scale drift & self-intersection in endless multi-room unfold:** Multiplicative aspect resampling drifts room sizes out of envelope; unconstrained gluing self-intersects or dead-ends. *Mitigation:* sample each room's dimensions independently from the stationary eye-height-anchored distribution, restrict gluing angles to the observed discrete subgroup $\Gamma \le \mathrm{Pin}(3,0,1)_{\mathbf{g}}$ so cycles satisfy $H = \pm 1$, and convert near-coincident opposing walls ($<2\delta_{\text{wall}}$) into shared loop-closing portals.
6. **Double-lighting when binding observed radiance as albedo:** Surfel colors carry source illumination; binding them directly as reflectance and adding inferred lights blows out contrast (failing G4). *Mitigation:* calibrate `Bind` albedos via closed-loop de-lighting against the renderer (or normalize to unit median irradiance per algebraic class) and scale inferred emitters by $(I, r)\propto(L^2, L)$.
7. **Thin slatted/trellis geometry defeating single-valued depth:** Bars near the depth-grid Nyquist period ($\sim 2\Delta_0$) oscillate between hit and sky. *Mitigation:* detect bimodal ray-traversal fraction $f\in(0.15,0.85)$ on the carrier blade and emit a partial-transmission distinction $T_{AB}=1-f$ with autocorrelation pitch $\hat{\tau}$ rather than forcing binary solid/open.
EXIT:0
