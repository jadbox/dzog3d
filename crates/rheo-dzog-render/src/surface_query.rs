//! One projection/hit/material/support protocol (F5.1).
//!
//! Every carrier in the renderer — observed witness/depth, observed mesh/leaf,
//! exact architecture/object, Holon DDA/field and the implicit shell — presents
//! the same [`SurfaceHit`]. Carrier precedence is explicit data, never a
//! carrier/role/game branch. A hit carries a deterministic support digest,
//! orientation parity, confidence, material/form and the unified provenance
//! join. An inferred carrier may never claim an observed form/page
//! (inferred-on-observed is refused); observed evidence never upgrades an
//! inferred label.

use rheo_dzog::provenance::{Origin, ProvenanceRecord};
use rheo_dzog::surface_form::SurfaceForm;

/// Schema label for serialized surface-hit records.
pub const SURFACE_QUERY_SCHEMA: &str = "rheo-surface-query/1";

/// Explicit carrier precedence, strongest first. Lower rank wins a query; ties
/// within a carrier class resolve by distance, then support digest, then parity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum SurfaceCarrier {
    /// Measured witness/depth crossing: authoritative over every inferred hit.
    ObservedWitnessDepth = 0,
    /// Observed mesh/DMESH leaf triangle.
    ObservedMeshLeaf = 1,
    /// Exact continuous architecture or object carrier.
    ExactArchitectureObject = 2,
    /// Coarse Holon DDA / field surface.
    HolonFieldDda = 3,
    /// Implicit room shell / fallback body.
    ImplicitShell = 4,
}

impl SurfaceCarrier {
    pub const ALL: [Self; 5] = [
        Self::ObservedWitnessDepth,
        Self::ObservedMeshLeaf,
        Self::ExactArchitectureObject,
        Self::HolonFieldDda,
        Self::ImplicitShell,
    ];

    pub const fn rank(self) -> u8 {
        self as u8
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::ObservedWitnessDepth => "observed_witness_depth",
            Self::ObservedMeshLeaf => "observed_mesh_leaf",
            Self::ExactArchitectureObject => "exact_architecture_object",
            Self::HolonFieldDda => "holon_field_dda",
            Self::ImplicitShell => "implicit_shell",
        }
    }

    /// Carrier-family provenance floor: witness/depth and observed mesh/leaf
    /// are observed carriers; the remaining classes are inferred carriers.
    pub const fn is_observed_carrier(self) -> bool {
        matches!(self, Self::ObservedWitnessDepth | Self::ObservedMeshLeaf)
    }
}

/// Deterministic 256-bit support digest (four independent FNV-1a lanes over
/// the canonical little-endian support key).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct SupportDigest(pub [u8; 32]);

impl SupportDigest {
    pub fn of(key: &SupportKey) -> Self {
        let mut bytes = Vec::with_capacity(36);
        bytes.extend_from_slice(&(key.carrier.rank() as u64).to_le_bytes());
        bytes.extend_from_slice(&key.primitive.to_le_bytes());
        bytes.extend_from_slice(&key.material.to_le_bytes());
        bytes.extend_from_slice(&key.form.to_le_bytes());
        bytes.extend_from_slice(&key.seed.to_le_bytes());
        let seeds = [
            0xcbf2_9ce4_8422_2325u64,
            0x9e37_79b9_7f4a_7c15u64,
            0xbf58_476d_1ce4_e5b9u64,
            0x94d0_49bb_1331_11ebu64,
        ];
        let mut out = [0u8; 32];
        for (lane, seed) in seeds.iter().copied().enumerate() {
            let mut hash = seed;
            for &byte in &bytes {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
            // SplitMix64 finalizer: every input bit reaches every output bit.
            let mut value = hash;
            value ^= value >> 30;
            value = value.wrapping_mul(0xbf58_476d_1ce4_e5b9);
            value ^= value >> 27;
            value = value.wrapping_mul(0x94d0_49bb_1331_11eb);
            value ^= value >> 31;
            out[lane * 8..lane * 8 + 8].copy_from_slice(&value.to_le_bytes());
        }
        Self(out)
    }

    pub fn hex(&self) -> String {
        let mut out = String::with_capacity(64);
        for byte in self.0 {
            out.push_str(&format!("{byte:02x}"));
        }
        out
    }
}

/// Identity of the support under a hit. The digest binds carrier class,
/// primitive identity, material handle, form id and material seed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SupportKey {
    pub carrier: SurfaceCarrier,
    pub primitive: u64,
    pub material: u32,
    pub form: u32,
    pub seed: u32,
}

impl SupportKey {
    pub fn digest(&self) -> SupportDigest {
        SupportDigest::of(self)
    }
}

/// Unified provenance join for a surface carrier and its material/form record.
/// The weaker evidence label wins (observed never upgrades); an inferred
/// carrier may not claim an observed form/page (inferred-on-observed refused).
pub fn join_provenance(
    carrier: ProvenanceRecord,
    form: ProvenanceRecord,
) -> Result<ProvenanceRecord, String> {
    carrier
        .validate()
        .map_err(|error| format!("surface query carrier provenance: {error}"))?;
    form.validate()
        .map_err(|error| format!("surface query form provenance: {error}"))?;
    if !carrier.origin.writes_evidence() && form.origin.writes_evidence() {
        return Err(format!(
            "surface query: inferred carrier {} cannot carry observed form origin {} (inferred-on-observed)",
            carrier.origin.label(),
            form.origin.label()
        ));
    }
    let (origin, producer) = if carrier.origin.rank() >= form.origin.rank() {
        (carrier.origin, carrier.producer)
    } else {
        (form.origin, form.producer)
    };
    let joined = ProvenanceRecord::new(origin, producer, carrier.generation.max(form.generation));
    joined.validate()?;
    Ok(joined)
}

/// One ray for the surface-query protocol.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceRay {
    pub origin: [f32; 3],
    pub direction: [f32; 3],
    pub tmax: f32,
}

impl SurfaceRay {
    pub fn validate(&self) -> Result<(), String> {
        if self
            .origin
            .iter()
            .chain(self.direction.iter())
            .any(|value| !value.is_finite())
            || !self.tmax.is_finite()
            || self.tmax <= 0.0
        {
            return Err("surface query ray is not finite".into());
        }
        let len2 = self.direction[0] * self.direction[0]
            + self.direction[1] * self.direction[1]
            + self.direction[2] * self.direction[2];
        if len2 <= 1.0e-16 {
            return Err("surface query ray direction is zero".into());
        }
        Ok(())
    }
}

/// Orientation parity of a hit relative to the query ray: `0` front-facing,
/// `1` back-facing (canonical normal points away from the ray origin).
pub fn parity_for_ray(normal: [f32; 3], direction: [f32; 3]) -> u8 {
    let dot = normal[0] * direction[0] + normal[1] * direction[1] + normal[2] * direction[2];
    u8::from(dot > 0.0)
}

/// One surface hit shared by visibility, shadow, GI, walk and transport.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceHit {
    pub carrier: SurfaceCarrier,
    pub t: f32,
    pub point: [f32; 3],
    pub normal: [f32; 3],
    pub support: SupportKey,
    pub support_digest: SupportDigest,
    /// 0 = front-facing for the query ray, 1 = back-facing.
    pub parity: u8,
    /// Joined provenance of carrier and material/form record.
    pub provenance: ProvenanceRecord,
    /// Provenance of the geometry carrier itself.
    pub carrier_provenance: ProvenanceRecord,
    pub confidence: f32,
    pub material: u32,
    pub form: SurfaceForm,
}

impl SurfaceHit {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        carrier: SurfaceCarrier,
        t: f32,
        point: [f32; 3],
        normal: [f32; 3],
        material: u32,
        form: SurfaceForm,
        carrier_provenance: ProvenanceRecord,
        support: SupportKey,
        confidence: f32,
        ray_direction: [f32; 3],
    ) -> Result<Self, String> {
        if support.carrier != carrier
            || support.material != material
            || support.form != form.form
            || support.seed != form.seed
        {
            return Err("surface query support key does not match the hit".into());
        }
        if !carrier_is_eligible(carrier, carrier_provenance) {
            return Err(format!(
                "surface query: observed carrier {} cannot carry inferred provenance {} (inferred-on-observed)",
                carrier.label(),
                carrier_provenance.origin.label()
            ));
        }
        let provenance = join_provenance(carrier_provenance, form.provenance)?;
        let len2 = normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2];
        if !len2.is_finite() || len2 <= 1.0e-16 {
            return Err("surface query hit normal is invalid".into());
        }
        if ray_direction
            .iter()
            .any(|value| !value.is_finite())
        {
            return Err("surface query ray direction is not finite".into());
        }
        let dir_len2 = ray_direction[0] * ray_direction[0]
            + ray_direction[1] * ray_direction[1]
            + ray_direction[2] * ray_direction[2];
        if dir_len2 <= 1.0e-16 {
            return Err("surface query ray direction is zero".into());
        }
        let hit = Self {
            carrier,
            t,
            point,
            normal,
            support,
            support_digest: support.digest(),
            parity: parity_for_ray(normal, ray_direction),
            provenance,
            carrier_provenance,
            confidence,
            material,
            form,
        };
        hit.validate()?;
        Ok(hit)
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.t.is_finite() || self.t < 0.0 {
            return Err("surface query hit distance is invalid".into());
        }
        if self
            .point
            .iter()
            .chain(self.normal.iter())
            .any(|value| !value.is_finite())
        {
            return Err("surface query hit geometry is not finite".into());
        }
        let len2 = self.normal[0] * self.normal[0]
            + self.normal[1] * self.normal[1]
            + self.normal[2] * self.normal[2];
        if len2 <= 1.0e-16 {
            return Err("surface query hit normal is zero".into());
        }
        if !self.confidence.is_finite() || !(0.0..=1.0).contains(&self.confidence) {
            return Err("surface query hit confidence is invalid".into());
        }
        if self.parity > 1 {
            return Err("surface query hit parity is invalid".into());
        }
        self.form.validate()?;
        self.carrier_provenance.validate()?;
        if !carrier_is_eligible(self.carrier, self.carrier_provenance) {
            return Err(format!(
                "surface query: observed carrier {} cannot carry inferred provenance {} (inferred-on-observed)",
                self.carrier.label(),
                self.carrier_provenance.origin.label()
            ));
        }
        if self.support.carrier != self.carrier
            || self.support.material != self.material
            || self.support.form != self.form.form
            || self.support.seed != self.form.seed
        {
            return Err("surface query support key does not match the hit".into());
        }
        if self.support_digest != self.support.digest() {
            return Err("surface query support digest does not match the support".into());
        }
        let joined = join_provenance(self.carrier_provenance, self.form.provenance)?;
        if self.provenance != joined {
            return Err("surface query provenance does not match the join law".into());
        }
        Ok(())
    }

    pub fn writes_evidence(&self) -> bool {
        self.provenance.origin.writes_evidence()
    }

    /// Deterministic precedence key: carrier rank, distance, digest, parity.
    pub fn selection_key(&self) -> (u8, f32, SupportDigest, u8) {
        (
            self.carrier.rank(),
            self.t,
            self.support_digest,
            self.parity,
        )
    }
}

/// One surface-query provider (a carrier, a registry, or a CPU reference).
pub trait SurfaceQuery {
    fn query(&self, ray: SurfaceRay) -> Option<SurfaceHit>;
}

/// Static carrier record before ray selection. Every carrier class presents
/// this one row; the provenance join, observed-carrier eligibility, support
/// digest and ray-relative parity are derived from it, so visibility, shadow,
/// GI and walk dispatch cannot choose a different law.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceCarrierRecord {
    pub carrier: SurfaceCarrier,
    pub primitive: u64,
    pub material: u32,
    pub form: SurfaceForm,
    pub carrier_provenance: ProvenanceRecord,
    pub confidence: f32,
    pub point: [f32; 3],
    pub normal: [f32; 3],
    pub t: f32,
}

impl SurfaceCarrierRecord {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        carrier: SurfaceCarrier,
        primitive: u64,
        material: u32,
        form: SurfaceForm,
        carrier_provenance: ProvenanceRecord,
        confidence: f32,
        point: [f32; 3],
        normal: [f32; 3],
        t: f32,
    ) -> Result<Self, String> {
        form.validate()?;
        carrier_provenance.validate()?;
        if !carrier_is_eligible(carrier, carrier_provenance) {
            return Err(format!(
                "surface query: observed carrier {} cannot carry inferred provenance {} (inferred-on-observed)",
                carrier.label(),
                carrier_provenance.origin.label()
            ));
        }
        // Refuse an inferred-on-observed carrier/form pair at registration,
        // not only when a ray happens to reach the hit.
        join_provenance(carrier_provenance, form.provenance)?;
        if !confidence.is_finite() || !(0.0..=1.0).contains(&confidence) {
            return Err("surface query carrier confidence is invalid".into());
        }
        if !t.is_finite() || t < 0.0 {
            return Err("surface query carrier distance is invalid".into());
        }
        if point.iter().chain(normal.iter()).any(|value| !value.is_finite()) {
            return Err("surface query carrier geometry is not finite".into());
        }
        let len2 = normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2];
        if len2 <= 1.0e-16 {
            return Err("surface query carrier normal is zero".into());
        }
        Ok(Self {
            carrier,
            primitive,
            material,
            form,
            carrier_provenance,
            confidence,
            point,
            normal,
            t,
        })
    }

    pub fn support_key(&self) -> SupportKey {
        SupportKey {
            carrier: self.carrier,
            primitive: self.primitive,
            material: self.material,
            form: self.form.form,
            seed: self.form.seed,
        }
    }

    pub fn support_digest(&self) -> SupportDigest {
        self.support_key().digest()
    }

    pub fn joined_provenance(&self) -> Result<ProvenanceRecord, String> {
        join_provenance(self.carrier_provenance, self.form.provenance)
    }

    /// Produce the protocol hit for a query direction. Geometry is the
    /// carrier's own recorded hit point/normal/distance; parity is relative to
    /// the query ray.
    pub fn to_hit(&self, ray_direction: [f32; 3]) -> Result<SurfaceHit, String> {
        SurfaceHit::new(
            self.carrier,
            self.t,
            self.point,
            self.normal,
            self.material,
            self.form,
            self.carrier_provenance,
            self.support_key(),
            self.confidence,
            ray_direction,
        )
    }
}

/// One deterministic carrier registry implementing [`SurfaceQuery`]. Entries
/// are validated at registration; selection is always
/// [`select_surface_hit`]'s explicit precedence law.
#[derive(Clone, Debug, Default)]
pub struct SurfaceQueryRegistry {
    entries: Vec<SurfaceCarrierRecord>,
}

impl SurfaceQueryRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, record: SurfaceCarrierRecord) -> Result<(), String> {
        // Re-run the same law even if the caller built the struct directly.
        SurfaceCarrierRecord::new(
            record.carrier,
            record.primitive,
            record.material,
            record.form,
            record.carrier_provenance,
            record.confidence,
            record.point,
            record.normal,
            record.t,
        )?;
        self.entries.push(record);
        Ok(())
    }

    pub fn entries(&self) -> &[SurfaceCarrierRecord] {
        &self.entries
    }

    pub fn select(&self, ray: SurfaceRay) -> Result<Option<SurfaceHit>, String> {
        ray.validate()?;
        let mut hits = Vec::with_capacity(self.entries.len());
        for entry in &self.entries {
            hits.push(entry.to_hit(ray.direction)?);
        }
        select_surface_hit(&hits, ray)
    }
}

impl SurfaceQuery for SurfaceQueryRegistry {
    fn query(&self, ray: SurfaceRay) -> Option<SurfaceHit> {
        self.select(ray).ok().flatten()
    }
}

/// Choose one hit under the explicit carrier precedence law. All candidates
/// are validated; hits beyond `ray.tmax` or with mismatched parity are not
/// eligible. Order is deterministic and independent of candidate order.
pub fn select_surface_hit(
    candidates: &[SurfaceHit],
    ray: SurfaceRay,
) -> Result<Option<SurfaceHit>, String> {
    ray.validate()?;
    let mut best: Option<SurfaceHit> = None;
    for hit in candidates {
        hit.validate()?;
        if hit.t > ray.tmax + 1.0e-6 {
            continue;
        }
        let expected_parity = parity_for_ray(hit.normal, ray.direction);
        if hit.parity != expected_parity {
            return Err(format!(
                "surface query: hit parity {} does not match ray parity {}",
                hit.parity, expected_parity
            ));
        }
        let replace = match &best {
            None => true,
            Some(current) => {
                if hit.carrier.rank() != current.carrier.rank() {
                    hit.carrier.rank() < current.carrier.rank()
                } else if (hit.t - current.t).abs() > 1.0e-6 {
                    hit.t < current.t
                } else if hit.support_digest != current.support_digest {
                    hit.support_digest < current.support_digest
                } else {
                    hit.parity < current.parity
                }
            }
        };
        if replace {
            best = Some(*hit);
        }
    }
    Ok(best)
}

impl SurfaceQuery for [SurfaceHit] {
    fn query(&self, ray: SurfaceRay) -> Option<SurfaceHit> {
        select_surface_hit(self, ray).ok().flatten()
    }
}

impl SurfaceQuery for Vec<SurfaceHit> {
    fn query(&self, ray: SurfaceRay) -> Option<SurfaceHit> {
        select_surface_hit(self, ray).ok().flatten()
    }
}

/// Build a deterministic carrier set for tests and CPU adapters.
pub fn carrier_is_eligible(carrier: SurfaceCarrier, provenance: ProvenanceRecord) -> bool {
    if carrier.is_observed_carrier() {
        provenance.origin.writes_evidence()
    } else {
        true
    }
}

/// Origin helper used by tests and adapters: the weaker of carrier and form.
pub fn joined_origin(carrier: Origin, form: Origin) -> Origin {
    carrier.join(form)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_dzog::observed_world::{
        AppearanceFace, AppearanceRecord, SpatialFormStats,
    };
    use rheo_dzog::provenance::ProducerRelation;

    fn observed_provenance() -> ProvenanceRecord {
        ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObservedEvidence, 1)
    }

    fn observed_form() -> SurfaceForm {
        SurfaceForm {
            albedo: [0.42, 0.36, 0.30],
            roughness: 0.55,
            metallic: 0.1,
            emission: 0.0,
            form: 9,
            form_scale: 0.4,
            spatial: SpatialFormStats {
                band_energy: [0.2, 0.3, 0.3, 0.2],
                orientation_anisotropy: 0.3,
                edge_density: 0.3,
                contrast: 0.25,
                periodicity_scale: 0.4,
                component_size_mean: 0.04,
                relief: 0.5,
                roughness: 0.55,
            },
            appearance: AppearanceRecord {
                face: AppearanceFace::Reflectance,
                coverage: 0.8,
                uv_u: [1.0, 0.0, 0.0],
                uv_v: [0.0, 1.0, 0.0],
                atlas_owner: 2,
                atlas_slot: 7,
                mip_owner: 3,
                sample_before_form: true,
            },
            coverage: 0.8,
            confidence: 0.7,
            seed: 0x1234_5678,
            provenance: observed_provenance(),
        }
    }

    fn inferred_form() -> SurfaceForm {
        let mut form = observed_form();
        form.provenance = ProvenanceRecord::inferred_closure(3);
        form.appearance.face = AppearanceFace::Reflectance;
        form.appearance.atlas_slot = 0;
        form.appearance.coverage = 0.0;
        form.coverage = 0.0;
        form.confidence = 0.0;
        form
    }

    fn hit(
        carrier: SurfaceCarrier,
        primitive: u64,
        t: f32,
        form: SurfaceForm,
        carrier_provenance: ProvenanceRecord,
        ray_dir: [f32; 3],
    ) -> SurfaceHit {
        let material = 4;
        let support = SupportKey {
            carrier,
            primitive,
            material,
            form: form.form,
            seed: form.seed,
        };
        SurfaceHit::new(
            carrier,
            t,
            [0.0, 0.0, t],
            [0.0, 0.0, -1.0],
            material,
            form,
            carrier_provenance,
            support,
            0.8,
            ray_dir,
        )
        .expect("valid surface hit")
    }

    fn ray() -> SurfaceRay {
        SurfaceRay {
            origin: [0.0; 3],
            direction: [0.0, 0.0, 1.0],
            tmax: 100.0,
        }
    }

    #[test]
    fn criterion_precedence_is_explicit_and_deterministic() {
        let ray = ray();
        let order = [
            (SurfaceCarrier::ObservedWitnessDepth, 5.0),
            (SurfaceCarrier::ObservedMeshLeaf, 4.0),
            (SurfaceCarrier::ExactArchitectureObject, 3.0),
            (SurfaceCarrier::HolonFieldDda, 2.0),
            (SurfaceCarrier::ImplicitShell, 1.0),
        ];
        let hits: Vec<SurfaceHit> = order
            .iter()
            .enumerate()
            .map(|(index, &(carrier, t))| {
                // Stronger carriers are farther: precedence, not distance,
                // must select the winner.
                let provenance = if carrier.is_observed_carrier() {
                    observed_provenance()
                } else {
                    ProvenanceRecord::inferred_closure(0)
                };
                let form = if carrier.is_observed_carrier() {
                    observed_form()
                } else {
                    inferred_form()
                };
                hit(
                    carrier,
                    index as u64 + 1,
                    t,
                    form,
                    provenance,
                    ray.direction,
                )
            })
            .collect();
        let mut remaining = hits.clone();
        for &(expected, _) in &order {
            let selected = select_surface_hit(&remaining, ray).unwrap().expect("winner");
            assert_eq!(selected.carrier, expected, "precedence order");
            remaining.retain(|candidate| candidate.carrier != expected);
        }
        assert!(select_surface_hit(&[], ray).unwrap().is_none());
        // Reversed candidate order yields the same winner.
        let mut reversed = hits.clone();
        reversed.reverse();
        assert_eq!(
            select_surface_hit(&reversed, ray).unwrap().unwrap().carrier,
            SurfaceCarrier::ObservedWitnessDepth
        );
        // Within one carrier class the nearest hit wins.
        let forward = hit(
            SurfaceCarrier::ExactArchitectureObject,
            10,
            4.0,
            inferred_form(),
            ProvenanceRecord::inferred_closure(0),
            ray.direction,
        );
        let near = hit(
            SurfaceCarrier::ExactArchitectureObject,
            11,
            2.0,
            inferred_form(),
            ProvenanceRecord::inferred_closure(0),
            ray.direction,
        );
        assert_eq!(
            select_surface_hit(&[forward, near], ray).unwrap().unwrap().t,
            2.0
        );
        assert_eq!(
            select_surface_hit(&[near, forward], ray).unwrap().unwrap().t,
            2.0
        );
    }

    #[test]
    fn inferred_on_observed_is_rejected_by_the_join_law() {
        let inferred_carrier = ProvenanceRecord::inferred_closure(2);
        let error = join_provenance(inferred_carrier, observed_form().provenance).unwrap_err();
        assert!(error.contains("inferred-on-observed"), "{error}");
        let support = SupportKey {
            carrier: SurfaceCarrier::HolonFieldDda,
            primitive: 1,
            material: 4,
            form: 9,
            seed: 0x1234_5678,
        };
        let error = SurfaceHit::new(
            SurfaceCarrier::HolonFieldDda,
            2.0,
            [0.0, 0.0, 2.0],
            [0.0, 0.0, -1.0],
            4,
            observed_form(),
            inferred_carrier,
            support,
            0.8,
            ray().direction,
        )
        .unwrap_err();
        assert!(error.contains("inferred-on-observed"), "{error}");
        // Observed evidence never upgrades an inferred form: the join is inferred.
        let joined = join_provenance(observed_provenance(), inferred_form().provenance).unwrap();
        assert_eq!(joined.origin, Origin::Inferred);
        assert_eq!(joined.producer, ProducerRelation::InferredClosure);
        assert_eq!(joined.generation, 3);
        assert_eq!(
            joined_origin(Origin::Observed, Origin::Inferred),
            Origin::Inferred
        );
        // Unlawful observed + template grammar is refused by provenance validate.
        let bad_form = ProvenanceRecord::new(Origin::Observed, ProducerRelation::TemplateGrammar, 0);
        let mut form = observed_form();
        form.provenance = bad_form;
        assert!(join_provenance(observed_provenance(), form.provenance).is_err());
        // A hit with an inferred carrier + inferred form is valid and labels inferred.
        let support = SupportKey {
            carrier: SurfaceCarrier::HolonFieldDda,
            primitive: 2,
            material: 4,
            form: 9,
            seed: 0x1234_5678,
        };
        let mut inferred = inferred_form();
        inferred.seed = support.seed;
        let hit = SurfaceHit::new(
            SurfaceCarrier::HolonFieldDda,
            2.0,
            [0.0, 0.0, 2.0],
            [0.0, 0.0, -1.0],
            4,
            inferred,
            ProvenanceRecord::inferred_closure(2),
            support,
            0.5,
            ray().direction,
        )
        .unwrap();
        hit.validate().unwrap();
        assert!(!hit.writes_evidence());
    }

    #[test]
    fn digest_and_parity_are_stable_and_sensitive() {
        let ray = ray();
        let base = SupportKey {
            carrier: SurfaceCarrier::ObservedMeshLeaf,
            primitive: 42,
            material: 4,
            form: 9,
            seed: 0x1234_5678,
        };
        let digest = base.digest();
        assert_eq!(digest, base.digest());
        assert_eq!(digest.hex().len(), 64);
        for changed in [
            SupportKey { carrier: SurfaceCarrier::ObservedWitnessDepth, ..base },
            SupportKey { primitive: 43, ..base },
            SupportKey { material: 5, ..base },
            SupportKey { form: 10, ..base },
            SupportKey { seed: 0x1234_5679, ..base },
        ] {
            assert_ne!(changed.digest(), digest);
        }
        let front = hit(
            SurfaceCarrier::ObservedMeshLeaf,
            42,
            3.0,
            observed_form(),
            observed_provenance(),
            ray.direction,
        );
        assert_eq!(front.parity, 0);
        assert_eq!(front.support_digest, digest);
        // Same support seen from behind flips parity, keeps digest.
        let mut back_ray = ray;
        back_ray.direction = [0.0, 0.0, -1.0];
        let back = hit(
            SurfaceCarrier::ObservedMeshLeaf,
            42,
            3.0,
            observed_form(),
            observed_provenance(),
            back_ray.direction,
        );
        assert_eq!(back.parity, 1);
        assert_eq!(back.support_digest, digest);
        // A tampered digest or parity is refused by validation/selection.
        let mut tampered = front;
        tampered.support_digest.0[0] ^= 0xff;
        assert!(tampered.validate().is_err());
        let mut bad_parity = front;
        bad_parity.parity = 1;
        assert!(select_surface_hit(&[bad_parity], ray).is_err());
        // Determinism: same inputs produce the same digest and parity.
        let again = hit(
            SurfaceCarrier::ObservedMeshLeaf,
            42,
            3.0,
            observed_form(),
            observed_provenance(),
            ray.direction,
        );
        assert_eq!(front, again);
    }

    #[test]
    fn query_trait_provides_one_protocol_for_carriers() {
        struct One(SurfaceHit);
        impl SurfaceQuery for One {
            fn query(&self, ray: SurfaceRay) -> Option<SurfaceHit> {
                select_surface_hit(&[self.0], ray).ok().flatten()
            }
        }
        let ray = ray();
        let observed = hit(
            SurfaceCarrier::ObservedMeshLeaf,
            1,
            4.0,
            observed_form(),
            observed_provenance(),
            ray.direction,
        );
        let provider = One(observed);
        assert_eq!(provider.query(ray).unwrap().carrier, SurfaceCarrier::ObservedMeshLeaf);
        let slice = vec![observed];
        assert_eq!(slice.query(ray).unwrap(), observed);
        // Hit beyond tmax does not participate.
        let close_ray = SurfaceRay { tmax: 1.0, ..ray };
        assert!(select_surface_hit(&[observed], close_ray).unwrap().is_none());
        // Eligibility uses provenance, not a carrier/role branch.
        assert!(carrier_is_eligible(
            SurfaceCarrier::ObservedMeshLeaf,
            observed_provenance()
        ));
        assert!(!carrier_is_eligible(
            SurfaceCarrier::ObservedMeshLeaf,
            ProvenanceRecord::inferred_closure(0)
        ));
        assert!(carrier_is_eligible(
            SurfaceCarrier::ImplicitShell,
            ProvenanceRecord::inferred_closure(0)
        ));
    }

    #[test]
    fn observed_carrier_requires_observed_provenance_and_registry_validates_all() {
        // An observed carrier cannot claim an inferred carrier provenance even
        // when the form itself is observed.
        let support = SupportKey {
            carrier: SurfaceCarrier::ObservedMeshLeaf,
            primitive: 9,
            material: 4,
            form: 9,
            seed: 0x1234_5678,
        };
        let error = SurfaceHit::new(
            SurfaceCarrier::ObservedMeshLeaf,
            2.0,
            [0.0, 0.0, 2.0],
            [0.0, 0.0, -1.0],
            4,
            observed_form(),
            ProvenanceRecord::inferred_closure(0),
            support,
            0.8,
            ray().direction,
        )
        .unwrap_err();
        assert!(error.contains("observed carrier"), "{error}");
        assert!(error.contains("inferred-on-observed"), "{error}");
        let error = SurfaceCarrierRecord::new(
            SurfaceCarrier::ObservedWitnessDepth,
            1,
            4,
            observed_form(),
            ProvenanceRecord::inferred_closure(0),
            0.7,
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
            1.0,
        )
        .unwrap_err();
        assert!(error.contains("observed carrier"), "{error}");
        // Inferred carriers with observed forms are refused at registration.
        let error = SurfaceCarrierRecord::new(
            SurfaceCarrier::HolonFieldDda,
            2,
            4,
            observed_form(),
            ProvenanceRecord::inferred_closure(0),
            0.7,
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
            1.0,
        )
        .unwrap_err();
        assert!(error.contains("inferred-on-observed"), "{error}");
        // A valid registry preserves digest/parity/confidence/material/form.
        let record = SurfaceCarrierRecord::new(
            SurfaceCarrier::ObservedMeshLeaf,
            9,
            4,
            observed_form(),
            observed_provenance(),
            0.63,
            [0.0, 0.0, 2.0],
            [0.0, 0.0, -1.0],
            2.0,
        )
        .expect("valid record");
        let hit = record.to_hit(ray().direction).expect("hit");
        assert_eq!(hit.support_digest, record.support_digest());
        assert_eq!(hit.parity, 0);
        assert_eq!(hit.confidence, 0.63);
        assert_eq!(hit.material, 4);
        assert_eq!(hit.form, observed_form());
        let mut registry = SurfaceQueryRegistry::new();
        registry.register(record).expect("register");
        let selected = registry.select(ray()).unwrap().expect("selected");
        assert_eq!(selected, hit);
        assert_eq!(registry.query(ray()).unwrap(), hit);
    }
}
