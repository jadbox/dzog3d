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

use rheo_dzog::observed_world::{
    AppearanceFace, AppearanceRecord, SpatialFormStats,
};
use rheo_dzog::provenance::{Origin, ProducerRelation, ProvenanceRecord};
use rheo_dzog::surface_form::SurfaceForm;

/// Schema label for serialized surface-hit records.
pub const SURFACE_QUERY_SCHEMA: &str = "rheo-surface-query/1";

/// Carrier-kind provenance origin codes shared with WGSL (same code table as
/// `SurfaceFormGpu::seed.y` / `architecture_surface_form`). Observed and
/// mirrored write evidence; the rest are inferred labels.
pub const SURFACE_CARRIER_ORIGIN_OBSERVED: u32 = 0;
pub const SURFACE_CARRIER_ORIGIN_MIRRORED: u32 = 1;
pub const SURFACE_CARRIER_ORIGIN_INFERRED: u32 = 2;
pub const SURFACE_CARRIER_ORIGIN_HYPOTHESIZED: u32 = 3;
pub const SURFACE_CARRIER_ORIGIN_RELIT: u32 = 4;
pub const SURFACE_CARRIER_ORIGIN_HYBRID: u32 = 5;
pub const SURFACE_CARRIER_ORIGIN_IMPORTED: u32 = 6;
pub const SURFACE_CARRIER_ORIGIN_NEW_INSTANCE: u32 = 7;
pub const SURFACE_CARRIER_ORIGIN_UNSUPPORTED: u32 = 8;
pub const SURFACE_CARRIER_ORIGIN_UNKNOWN: u32 = 9;
/// Highest origin code that writes evidence (`Observed`, `Mirrored`).
pub const SURFACE_CARRIER_ORIGIN_EVIDENCE_MAX: u32 = SURFACE_CARRIER_ORIGIN_MIRRORED;
/// Sentinel for "no per-hit origin override; use the carrier table row".
pub const SURFACE_CARRIER_ORIGIN_NONE: u32 = u32::MAX;

pub const SURFACE_CARRIER_PRODUCER_OBSERVED_EVIDENCE: u32 = 0;
pub const SURFACE_CARRIER_PRODUCER_SEED_CONTACT: u32 = 1;
pub const SURFACE_CARRIER_PRODUCER_INFERRED_CLOSURE: u32 = 2;
pub const SURFACE_CARRIER_PRODUCER_TEMPLATE_GRAMMAR: u32 = 3;
pub const SURFACE_CARRIER_PRODUCER_OBSERVER_VIEWPORT: u32 = 4;
pub const SURFACE_CARRIER_PRODUCER_OBSERVER_HELD: u32 = 5;

/// Number of carrier kinds in the fixed GPU carrier table (one row per kind,
/// indexed by [`SurfaceCarrier::rank`]).
pub const SURFACE_CARRIER_KIND_COUNT: usize = SurfaceCarrier::ALL.len();
/// Byte size of one GPU carrier registry row: six `vec4<u32>` (24 words).
pub const SURFACE_CARRIER_GPU_ROW_BYTES: usize = 96;

/// Encode an [`Origin`] in the renderer's stable little-endian code table.
pub const fn origin_code(origin: Origin) -> u32 {
    match origin {
        Origin::Observed => SURFACE_CARRIER_ORIGIN_OBSERVED,
        Origin::Mirrored => SURFACE_CARRIER_ORIGIN_MIRRORED,
        Origin::Inferred => SURFACE_CARRIER_ORIGIN_INFERRED,
        Origin::Hypothesized => SURFACE_CARRIER_ORIGIN_HYPOTHESIZED,
        Origin::Relit => SURFACE_CARRIER_ORIGIN_RELIT,
        Origin::Hybrid => SURFACE_CARRIER_ORIGIN_HYBRID,
        Origin::Imported => SURFACE_CARRIER_ORIGIN_IMPORTED,
        Origin::NewInstance => SURFACE_CARRIER_ORIGIN_NEW_INSTANCE,
        Origin::Unsupported => SURFACE_CARRIER_ORIGIN_UNSUPPORTED,
        Origin::Unknown => SURFACE_CARRIER_ORIGIN_UNKNOWN,
    }
}

/// Decode an [`Origin`] from the renderer's stable code table.
pub const fn origin_from_code(code: u32) -> Option<Origin> {
    Some(match code {
        SURFACE_CARRIER_ORIGIN_OBSERVED => Origin::Observed,
        SURFACE_CARRIER_ORIGIN_MIRRORED => Origin::Mirrored,
        SURFACE_CARRIER_ORIGIN_INFERRED => Origin::Inferred,
        SURFACE_CARRIER_ORIGIN_HYPOTHESIZED => Origin::Hypothesized,
        SURFACE_CARRIER_ORIGIN_RELIT => Origin::Relit,
        SURFACE_CARRIER_ORIGIN_HYBRID => Origin::Hybrid,
        SURFACE_CARRIER_ORIGIN_IMPORTED => Origin::Imported,
        SURFACE_CARRIER_ORIGIN_NEW_INSTANCE => Origin::NewInstance,
        SURFACE_CARRIER_ORIGIN_UNSUPPORTED => Origin::Unsupported,
        SURFACE_CARRIER_ORIGIN_UNKNOWN => Origin::Unknown,
        _ => return None,
    })
}

pub const fn origin_code_writes_evidence(code: u32) -> bool {
    code <= SURFACE_CARRIER_ORIGIN_EVIDENCE_MAX
}

pub const fn producer_code(producer: ProducerRelation) -> u32 {
    producer.code() as u32
}

pub fn producer_from_code(code: u32) -> Option<ProducerRelation> {
    u8::try_from(code)
        .ok()
        .and_then(ProducerRelation::from_code)
}

/// Origin rank used by the join law (Observed strongest, Unknown weakest),
/// mapped onto the shared code table. Matches [`Origin::rank`].
pub const fn origin_code_rank(code: u32) -> u8 {
    match code {
        SURFACE_CARRIER_ORIGIN_OBSERVED => 0,
        SURFACE_CARRIER_ORIGIN_MIRRORED => 1,
        SURFACE_CARRIER_ORIGIN_RELIT => 2,
        SURFACE_CARRIER_ORIGIN_HYBRID => 3,
        SURFACE_CARRIER_ORIGIN_INFERRED => 4,
        SURFACE_CARRIER_ORIGIN_HYPOTHESIZED => 5,
        SURFACE_CARRIER_ORIGIN_IMPORTED => 6,
        SURFACE_CARRIER_ORIGIN_NEW_INSTANCE => 7,
        SURFACE_CARRIER_ORIGIN_UNSUPPORTED => 8,
        _ => 9,
    }
}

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

    /// First 128 bits as little-endian 32-bit words (GPU row `digest_lo`).
    pub fn low_words(&self) -> [u32; 4] {
        let mut words = [0u32; 4];
        for (index, word) in words.iter_mut().enumerate() {
            *word = u32::from_le_bytes(self.0[index * 4..index * 4 + 4].try_into().unwrap());
        }
        words
    }

    /// Second 128 bits as little-endian 32-bit words (GPU row `digest_hi`).
    pub fn high_words(&self) -> [u32; 4] {
        let mut words = [0u32; 4];
        for (index, word) in words.iter_mut().enumerate() {
            let at = 16 + index * 4;
            *word = u32::from_le_bytes(self.0[at..at + 4].try_into().unwrap());
        }
        words
    }

    /// Reconstruct a digest from the two GPU word lanes.
    pub fn from_words(lo: [u32; 4], hi: [u32; 4]) -> Self {
        let mut bytes = [0u8; 32];
        for (index, word) in lo.iter().chain(hi.iter()).enumerate() {
            bytes[index * 4..index * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
        Self(bytes)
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
    /// Optional explicit observed field-atlas tile. `None` derives the tile
    /// from `form.observed_page_slot()` under the provenance join.
    pub field_tile: Option<u32>,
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
            field_tile: None,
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

    /// Observed field-atlas tile carried by this record, or
    /// [`crate::room::SURFACE_ATLAS_NONE`] when the joined provenance does not
    /// write evidence or the form owns no page.
    pub fn field_tile(&self) -> u32 {
        let evidence = self
            .joined_provenance()
            .is_ok_and(|p| p.origin.writes_evidence())
            && self.form.provenance.origin.writes_evidence();
        if !evidence {
            return crate::room::SURFACE_ATLAS_NONE;
        }
        match self.field_tile {
            Some(tile) => tile,
            None => carrier_tile_for_form(&self.form, true),
        }
    }

    /// Attach an explicit observed field-atlas tile to this record. Inferred
    /// carriers/forms refuse any observed tile (inferred-on-observed); the
    /// form row itself is preserved verbatim.
    pub fn with_field_tile(mut self, tile: u32) -> Result<Self, String> {
        self = Self::new(
            self.carrier,
            self.primitive,
            self.material,
            self.form,
            self.carrier_provenance,
            self.confidence,
            self.point,
            self.normal,
            self.t,
        )?;
        let none = crate::room::SURFACE_ATLAS_NONE;
        if tile == none {
            self.field_tile = None;
            return Ok(self);
        }
        if tile as usize >= crate::room::FIELD_ATLAS_SLOTS {
            return Err(format!("surface carrier field tile {tile} is out of bounds"));
        }
        let joined = self.joined_provenance()?;
        if !joined.origin.writes_evidence() || !self.form.provenance.origin.writes_evidence() {
            return Err(format!(
                "surface carrier {} cannot claim observed field tile {tile} on inferred provenance",
                self.carrier.label()
            ));
        }
        self.field_tile = Some(tile);
        Ok(self)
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
        if let Some(tile) = record.field_tile {
            if tile != crate::room::SURFACE_ATLAS_NONE {
                if tile as usize >= crate::room::FIELD_ATLAS_SLOTS {
                    return Err(format!("surface carrier field tile {tile} is out of bounds"));
                }
                let joined = join_provenance(record.carrier_provenance, record.form.provenance)?;
                if !joined.origin.writes_evidence()
                    || !record.form.provenance.origin.writes_evidence()
                {
                    return Err(format!(
                        "surface carrier {} cannot claim observed field tile {tile} on inferred provenance",
                        record.carrier.label()
                    ));
                }
            }
        }
        self.entries.push(record);
        Ok(())
    }

    pub fn entries(&self) -> &[SurfaceCarrierRecord] {
        &self.entries
    }

    /// Replace the complete carrier set atomically. Every record is validated
    /// through the join law before the previous set is swapped out.
    pub fn replace(&mut self, records: &[SurfaceCarrierRecord]) -> Result<(), String> {
        let mut next = Self::new();
        for (index, record) in records.iter().enumerate() {
            next.register(record.clone())
                .map_err(|error| format!("surface carrier record {index}: {error}"))?;
        }
        *self = next;
        Ok(())
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Project the registry onto the bounded GPU carrier table.
    pub fn gpu_table(&self) -> Result<SurfaceCarrierGpuTable, String> {
        SurfaceCarrierGpuTable::from_registry(self)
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

/// Derive the observed field-atlas tile carried by a form under an evidence
/// join. Inferred records never expose an observed tile.
fn carrier_tile_for_form(form: &SurfaceForm, writes_evidence: bool) -> u32 {
    if !writes_evidence || !form.provenance.origin.writes_evidence() {
        return crate::room::SURFACE_ATLAS_NONE;
    }
    match form.observed_page_slot() {
        Some(tile) if (tile as usize) < crate::room::FIELD_ATLAS_SLOTS => u32::from(tile),
        _ => crate::room::SURFACE_ATLAS_NONE,
    }
}

/// One GPU carrier registry row (96 bytes, six `vec4<u32>` in WGSL).
///
/// The row is the one GPU-side provenance/digest/parity/confidence/material/
/// form/enabled/tile record for its carrier kind. `surface_carriers[rank]` is
/// the single truth the shader reads: it gates carrier paths, supplies fallback
/// form provenance and carries the support digest/parity metadata.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SurfaceCarrierGpu {
    /// Support digest bytes 0..16 as little-endian words.
    pub digest_lo: [u32; 4],
    /// Support digest bytes 16..32 as little-endian words.
    pub digest_hi: [u32; 4],
    /// `[carrier_kind, enabled, parity, observed_carrier_class]`.
    pub identity: [u32; 4],
    /// `[material, form, seed, confidence.to_bits()]`.
    pub surface: [u32; 4],
    /// `[origin_code, producer_code, generation, writes_evidence]`.
    pub provenance: [u32; 4],
    /// `[primitive_lo, primitive_hi, field_tile, reserved]`.
    pub support: [u32; 4],
}

impl SurfaceCarrierGpu {
    /// Disabled placeholder row for a carrier kind.
    pub fn disabled(carrier: SurfaceCarrier) -> Self {
        let digest = SupportKey {
            carrier,
            primitive: 0,
            material: u32::MAX,
            form: 0,
            seed: 0,
        }
        .digest();
        Self {
            digest_lo: digest.low_words(),
            digest_hi: digest.high_words(),
            identity: [
                u32::from(carrier.rank()),
                0,
                0,
                u32::from(carrier.is_observed_carrier()),
            ],
            surface: [u32::MAX, 0, 0, 0.0f32.to_bits()],
            provenance: [
                SURFACE_CARRIER_ORIGIN_UNKNOWN,
                SURFACE_CARRIER_PRODUCER_INFERRED_CLOSURE,
                0,
                0,
            ],
            support: [0, 0, crate::room::SURFACE_ATLAS_NONE, 0],
        }
    }

    /// Build a row directly from one validated carrier record. The record is
    /// re-validated through [`SurfaceCarrierRecord::new`] so a hand-built
    /// struct cannot bypass eligibility or the provenance join law.
    pub fn from_record(record: &SurfaceCarrierRecord, enabled: bool) -> Result<Self, String> {
        Self::from_record_with_parity(record, enabled, 0)
    }

    /// As [`Self::from_record`] with an explicit orientation parity bit.
    pub fn from_record_with_parity(
        record: &SurfaceCarrierRecord,
        enabled: bool,
        parity: u8,
    ) -> Result<Self, String> {
        if parity > 1 {
            return Err("surface carrier GPU parity must be 0 or 1".into());
        }
        let validated = SurfaceCarrierRecord::new(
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
        let joined = validated.joined_provenance()?;
        let key = validated.support_key();
        let digest = key.digest();
        let tile = if joined.origin.writes_evidence()
            && validated.form.provenance.origin.writes_evidence()
        {
            match record.field_tile {
                Some(tile) => {
                    if tile != crate::room::SURFACE_ATLAS_NONE
                        && tile as usize >= crate::room::FIELD_ATLAS_SLOTS
                    {
                        return Err(format!("surface carrier GPU field tile {tile} is out of bounds"));
                    }
                    tile
                }
                None => carrier_tile_for_form(&validated.form, true),
            }
        } else {
            if record.field_tile.is_some_and(|tile| tile != crate::room::SURFACE_ATLAS_NONE) {
                return Err(
                    "surface carrier GPU inferred row cannot carry an observed field tile".into(),
                );
            }
            crate::room::SURFACE_ATLAS_NONE
        };
        let row = Self {
            digest_lo: digest.low_words(),
            digest_hi: digest.high_words(),
            identity: [
                u32::from(validated.carrier.rank()),
                u32::from(enabled),
                u32::from(parity),
                u32::from(validated.carrier.is_observed_carrier()),
            ],
            surface: [
                validated.material,
                validated.form.form,
                validated.form.seed,
                validated.confidence.to_bits(),
            ],
            provenance: [
                origin_code(joined.origin),
                producer_code(joined.producer),
                joined.generation,
                u32::from(joined.origin.writes_evidence()),
            ],
            support: [
                validated.primitive as u32,
                (validated.primitive >> 32) as u32,
                tile,
                0,
            ],
        };
        row.validate()?;
        Ok(row)
    }

    /// Build a row from a validated protocol hit. The hit's parity, support
    /// digest and joined provenance propagate verbatim into the GPU table.
    pub fn from_hit(hit: &SurfaceHit, enabled: bool) -> Result<Self, String> {
        hit.validate()?;
        let tile = carrier_tile_for_form(&hit.form, hit.provenance.origin.writes_evidence());
        let row = Self {
            digest_lo: hit.support_digest.low_words(),
            digest_hi: hit.support_digest.high_words(),
            identity: [
                u32::from(hit.carrier.rank()),
                u32::from(enabled),
                u32::from(hit.parity),
                u32::from(hit.carrier.is_observed_carrier()),
            ],
            surface: [
                hit.material,
                hit.form.form,
                hit.form.seed,
                hit.confidence.to_bits(),
            ],
            provenance: [
                origin_code(hit.provenance.origin),
                producer_code(hit.provenance.producer),
                hit.provenance.generation,
                u32::from(hit.provenance.origin.writes_evidence()),
            ],
            support: [
                hit.support.primitive as u32,
                (hit.support.primitive >> 32) as u32,
                tile,
                0,
            ],
        };
        row.validate()?;
        Ok(row)
    }

    /// Build a class-level row from one carrier provenance/form record. Used
    /// by renderer bootstrap rows and adapter tests.
    #[allow(clippy::too_many_arguments)]
    pub fn from_class(
        carrier: SurfaceCarrier,
        primitive: u64,
        material: u32,
        form: SurfaceForm,
        carrier_provenance: ProvenanceRecord,
        confidence: f32,
        parity: u8,
        enabled: bool,
    ) -> Result<Self, String> {
        let record = SurfaceCarrierRecord::new(
            carrier,
            primitive,
            material,
            form,
            carrier_provenance,
            confidence,
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            0.0,
        )?;
        Self::from_record_with_parity(&record, enabled, parity)
    }

    pub fn carrier(&self) -> Option<SurfaceCarrier> {
        SurfaceCarrier::ALL
            .into_iter()
            .find(|carrier| u32::from(carrier.rank()) == self.identity[0])
    }

    pub fn enabled(&self) -> bool {
        self.identity[1] != 0
    }

    pub fn parity(&self) -> u8 {
        self.identity[2] as u8
    }

    pub fn is_observed_carrier_class(&self) -> bool {
        self.identity[3] != 0
    }

    pub fn material(&self) -> u32 {
        self.surface[0]
    }

    pub fn form_id(&self) -> u32 {
        self.surface[1]
    }

    pub fn form_seed(&self) -> u32 {
        self.surface[2]
    }

    pub fn confidence(&self) -> f32 {
        f32::from_bits(self.surface[3])
    }

    pub fn digest(&self) -> SupportDigest {
        SupportDigest::from_words(self.digest_lo, self.digest_hi)
    }

    pub fn primitive(&self) -> u64 {
        u64::from(self.support[0]) | (u64::from(self.support[1]) << 32)
    }

    /// Observed field-atlas tile carried by this row, or
    /// [`crate::room::SURFACE_ATLAS_NONE`].
    pub fn field_tile(&self) -> u32 {
        self.support[2]
    }

    pub fn support_key(&self) -> Option<SupportKey> {
        Some(SupportKey {
            carrier: self.carrier()?,
            primitive: self.primitive(),
            material: self.surface[0],
            form: self.surface[1],
            seed: self.surface[2],
        })
    }

    pub fn provenance(&self) -> Option<ProvenanceRecord> {
        let origin = origin_from_code(self.provenance[0])?;
        let producer = producer_from_code(self.provenance[1])?;
        Some(ProvenanceRecord::new(
            origin,
            producer,
            self.provenance[2],
        ))
    }

    pub fn validate(&self) -> Result<(), String> {
        let carrier = self
            .carrier()
            .ok_or_else(|| "surface carrier GPU kind is invalid".to_string())?;
        if self.identity[1] > 1 || self.identity[2] > 1 || self.identity[3] > 1 {
            return Err("surface carrier GPU flags are invalid".into());
        }
        if self.identity[3] != u32::from(carrier.is_observed_carrier()) {
            return Err("surface carrier GPU observed flag does not match its kind".into());
        }
        let confidence = self.confidence();
        if !confidence.is_finite() || !(0.0..=1.0).contains(&confidence) {
            return Err("surface carrier GPU confidence is invalid".into());
        }
        let provenance = self
            .provenance()
            .ok_or_else(|| "surface carrier GPU provenance code is invalid".to_string())?;
        provenance.validate()?;
        let expected_flag = u32::from(provenance.origin.writes_evidence());
        if self.provenance[3] != expected_flag {
            return Err("surface carrier GPU provenance evidence flag is inconsistent".into());
        }
        let tile = self.field_tile();
        if tile != crate::room::SURFACE_ATLAS_NONE {
            if tile as usize >= crate::room::FIELD_ATLAS_SLOTS {
                return Err("surface carrier GPU field tile is out of bounds".into());
            }
            if !provenance.origin.writes_evidence() {
                return Err(
                    "surface carrier GPU inferred row cannot carry an observed field tile".into(),
                );
            }
        }
        if self.digest() != self.support_key().unwrap().digest() {
            return Err("surface carrier GPU digest does not match its support".into());
        }
        Ok(())
    }
}

/// Fixed bounded GPU carrier registry: one validated row per carrier kind in
/// deterministic [`SurfaceCarrier::rank`] order. This is the table uploaded
/// to `room.wgsl` binding 66.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceCarrierGpuTable {
    rows: [SurfaceCarrierGpu; SURFACE_CARRIER_KIND_COUNT],
}

impl Default for SurfaceCarrierGpuTable {
    fn default() -> Self {
        Self::new()
    }
}

impl SurfaceCarrierGpuTable {
    pub fn new() -> Self {
        let mut rows = [SurfaceCarrierGpu::disabled(SurfaceCarrier::ObservedWitnessDepth); SURFACE_CARRIER_KIND_COUNT];
        for (index, carrier) in SurfaceCarrier::ALL.into_iter().enumerate() {
            rows[index] = SurfaceCarrierGpu::disabled(carrier);
        }
        Self { rows }
    }

    pub fn row(&self, carrier: SurfaceCarrier) -> &SurfaceCarrierGpu {
        &self.rows[carrier.rank() as usize]
    }

    pub fn rows(&self) -> &[SurfaceCarrierGpu] {
        &self.rows
    }

    pub fn set_row(&mut self, row: SurfaceCarrierGpu) -> Result<(), String> {
        row.validate()?;
        let carrier = row
            .carrier()
            .ok_or_else(|| "surface carrier GPU kind is invalid".to_string())?;
        self.rows[carrier.rank() as usize] = row;
        Ok(())
    }

    /// Update any subset of carrier rows atomically. Every row is validated
    /// before the table mutates; a rejected row leaves the previous table
    /// intact.
    pub fn update_rows_atomic(&mut self, rows: &[SurfaceCarrierGpu]) -> Result<(), String> {
        let mut next = self.clone();
        for (index, row) in rows.iter().enumerate() {
            row.validate()
                .map_err(|error| format!("surface carrier row {index}: {error}"))?;
            let carrier = row
                .carrier()
                .ok_or_else(|| format!("surface carrier row {index}: GPU kind is invalid"))?;
            next.rows[carrier.rank() as usize] = *row;
        }
        next.validate()?;
        *self = next;
        Ok(())
    }

    /// Project a batch of carrier records onto the existing table atomically.
    /// Kinds named by the batch are folded deterministically; unmentioned
    /// kinds and each row's explicit enabled flag are preserved. A rejected
    /// record leaves the previous table intact.
    pub fn update_records_atomic(
        &mut self,
        records: &[SurfaceCarrierRecord],
    ) -> Result<(), String> {
        let mut grouped: [Vec<SurfaceCarrierRecord>; SURFACE_CARRIER_KIND_COUNT] =
            std::array::from_fn(|_| Vec::new());
        for (index, record) in records.iter().enumerate() {
            let projected = SurfaceCarrierGpu::from_record(record, true)
                .map_err(|error| format!("surface carrier record {index}: {error}"))?;
            let carrier = projected
                .carrier()
                .ok_or_else(|| format!("surface carrier record {index}: kind is invalid"))?;
            grouped[carrier.rank() as usize].push(record.clone());
        }
        let mut next = self.clone();
        for (index, subset) in grouped.iter().enumerate() {
            if subset.is_empty() {
                continue;
            }
            let projected = Self::from_records(subset)?;
            let mut row = *projected.row(SurfaceCarrier::ALL[index]);
            row.identity[1] = self.rows[index].identity[1];
            row.validate()?;
            next.rows[index] = row;
        }
        next.validate()?;
        *self = next;
        Ok(())
    }

    pub fn set_enabled(&mut self, carrier: SurfaceCarrier, enabled: bool) -> &mut Self {
        self.rows[carrier.rank() as usize].identity[1] = u32::from(enabled);
        self
    }

    pub fn enabled(&self, carrier: SurfaceCarrier) -> bool {
        self.rows[carrier.rank() as usize].enabled()
    }

    pub fn validate(&self) -> Result<(), String> {
        for (index, row) in self.rows.iter().enumerate() {
            row.validate()?;
            if row.identity[0] as usize != index {
                return Err(format!(
                    "surface carrier GPU row {index} has kind {} in the wrong slot",
                    row.identity[0]
                ));
            }
        }
        Ok(())
    }

    pub fn bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.rows)
    }

    /// Validated upload payload padded to the fixed GPU table byte size.
    pub fn upload_bytes(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let bytes = self.bytes();
        let mut padded = vec![0u8; SURFACE_CARRIER_KIND_COUNT * SURFACE_CARRIER_GPU_ROW_BYTES];
        let len = bytes.len().min(padded.len());
        padded[..len].copy_from_slice(&bytes[..len]);
        Ok(padded)
    }

    /// Project a list of validated carrier records onto the bounded table.
    /// Multiple records of one kind fold deterministically: the lowest
    /// support digest is the representative row (digest/form/material/seed/
    /// primitive), confidence is the minimum and provenance is the join floor
    /// across all records. Input order never changes the result.
    pub fn from_records(records: &[SurfaceCarrierRecord]) -> Result<Self, String> {
        let mut grouped: [Vec<SurfaceCarrierGpu>; SURFACE_CARRIER_KIND_COUNT] =
            std::array::from_fn(|_| Vec::new());
        for (index, record) in records.iter().enumerate() {
            let row = SurfaceCarrierGpu::from_record(record, true)
                .map_err(|error| format!("surface carrier record {index}: {error}"))?;
            grouped[row.carrier().unwrap().rank() as usize].push(row);
        }
        let mut table = Self::new();
        for (index, rows) in grouped.iter_mut().enumerate() {
            if rows.is_empty() {
                continue;
            }
            rows.sort_by(|a, b| {
                a.digest()
                    .cmp(&b.digest())
                    .then_with(|| a.primitive().cmp(&b.primitive()))
                    .then_with(|| a.surface.cmp(&b.surface))
            });
            let mut merged = rows[0];
            merged.identity[1] = u32::from(rows.iter().any(|row| row.enabled()));
            let mut provenance = merged.provenance().unwrap();
            let mut confidence = merged.confidence();
            for row in rows.iter().skip(1) {
                let next = row.provenance().unwrap();
                let origin = provenance.origin.join(next.origin);
                let producer = if provenance.origin.rank() >= next.origin.rank() {
                    provenance.producer
                } else {
                    next.producer
                };
                provenance = ProvenanceRecord::new(
                    origin,
                    producer,
                    provenance.generation.max(next.generation),
                );
                confidence = confidence.min(row.confidence());
            }
            provenance.validate()?;
            merged.provenance = [
                origin_code(provenance.origin),
                producer_code(provenance.producer),
                provenance.generation,
                u32::from(provenance.origin.writes_evidence()),
            ];
            merged.surface[3] = confidence.to_bits();
            if !provenance.origin.writes_evidence() {
                merged.support[2] = crate::room::SURFACE_ATLAS_NONE;
            }
            merged.validate()?;
            if merged.identity[0] as usize != index {
                return Err("surface carrier GPU table slot mismatch".into());
            }
            table.rows[index] = merged;
        }
        table.validate()?;
        Ok(table)
    }

    pub fn from_registry(registry: &SurfaceQueryRegistry) -> Result<Self, String> {
        Self::from_records(registry.entries())
    }

    /// Project hit records onto the table; `enabled` selects which carrier
    /// kinds participate. Used by CPU mirrors and tests to prove hit parity /
    /// digest / provenance metadata propagation.
    pub fn from_hits(
        hits: &[SurfaceHit],
        enabled: [bool; SURFACE_CARRIER_KIND_COUNT],
    ) -> Result<Self, String> {
        let mut grouped: [Vec<SurfaceCarrierGpu>; SURFACE_CARRIER_KIND_COUNT] =
            std::array::from_fn(|_| Vec::new());
        for (index, hit) in hits.iter().enumerate() {
            let kind = hit.carrier.rank() as usize;
            let row = SurfaceCarrierGpu::from_hit(hit, enabled[kind])
                .map_err(|error| format!("surface query hit {index}: {error}"))?;
            grouped[kind].push(row);
        }
        let mut table = Self::new();
        for (index, rows) in grouped.iter_mut().enumerate() {
            if rows.is_empty() {
                continue;
            }
            rows.sort_by(|a, b| {
                a.digest()
                    .cmp(&b.digest())
                    .then_with(|| a.identity[2].cmp(&b.identity[2]))
                    .then_with(|| a.support.cmp(&b.support))
            });
            let mut merged = rows[0];
            merged.identity[1] = u32::from(rows.iter().any(|row| row.enabled()));
            let mut provenance = merged.provenance().unwrap();
            let mut confidence = merged.confidence();
            for row in rows.iter().skip(1) {
                let next = row.provenance().unwrap();
                let origin = provenance.origin.join(next.origin);
                let producer = if provenance.origin.rank() >= next.origin.rank() {
                    provenance.producer
                } else {
                    next.producer
                };
                provenance =
                    ProvenanceRecord::new(origin, producer, provenance.generation.max(next.generation));
                confidence = confidence.min(row.confidence());
            }
            provenance.validate()?;
            merged.provenance = [
                origin_code(provenance.origin),
                producer_code(provenance.producer),
                provenance.generation,
                u32::from(provenance.origin.writes_evidence()),
            ];
            merged.surface[3] = confidence.to_bits();
            if !provenance.origin.writes_evidence() {
                merged.support[2] = crate::room::SURFACE_ATLAS_NONE;
            }
            merged.validate()?;
            table.rows[index] = merged;
        }
        table.validate()?;
        Ok(table)
    }
}

/// Neutral validated `SurfaceForm` used only to bootstrap a carrier-class GPU
/// row when no primitive form is registered yet. It owns no observed page.
pub fn carrier_form_placeholder(
    provenance: ProvenanceRecord,
    seed: u32,
) -> Result<SurfaceForm, String> {
    provenance.validate()?;
    let form = SurfaceForm {
        albedo: [0.35, 0.33, 0.30],
        roughness: 0.70,
        metallic: 0.0,
        emission: 0.0,
        form: 0,
        form_scale: 0.5,
        spatial: SpatialFormStats {
            band_energy: [0.25, 0.25, 0.25, 0.25],
            orientation_anisotropy: 0.0,
            edge_density: 0.05,
            contrast: 0.10,
            periodicity_scale: 0.0,
            component_size_mean: 0.45,
            relief: 0.10,
            roughness: 0.70,
        },
        order: Default::default(),
        order_style: Default::default(),
        appearance: AppearanceRecord {
            face: AppearanceFace::Reflectance,
            coverage: 0.0,
            uv_u: [1.0, 0.0, 0.0],
            uv_v: [0.0, 1.0, 0.0],
            atlas_owner: 0,
            atlas_slot: 0,
            mip_owner: 0,
            sample_before_form: false,
        },
        coverage: 0.0,
        confidence: 0.5,
        seed,
        provenance,
    };
    form.validate()?;
    Ok(form)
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
            order: Default::default(),
            order_style: Default::default(),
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

    fn kind_record(carrier: SurfaceCarrier, material: u32, confidence: f32) -> SurfaceCarrierRecord {
        let (form, provenance) = if carrier.is_observed_carrier() {
            (observed_form(), observed_provenance())
        } else {
            (inferred_form(), ProvenanceRecord::inferred_closure(2))
        };
        SurfaceCarrierRecord::new(
            carrier,
            carrier.rank() as u64 + 10,
            material,
            form,
            provenance,
            confidence,
            [0.0, 0.0, carrier.rank() as f32 + 1.0],
            [0.0, 0.0, -1.0],
            carrier.rank() as f32 + 1.0,
        )
        .expect("valid carrier class record")
    }

    #[test]
    fn gpu_carrier_table_serializes_layout_and_propagates_metadata() {
        assert_eq!(std::mem::size_of::<SurfaceCarrierGpu>(), SURFACE_CARRIER_GPU_ROW_BYTES);
        assert_eq!(SURFACE_CARRIER_GPU_ROW_BYTES, 96);
        assert_eq!(SURFACE_CARRIER_KIND_COUNT, 5);
        let records: Vec<SurfaceCarrierRecord> = SurfaceCarrier::ALL
            .into_iter()
            .enumerate()
            .map(|(index, carrier)| kind_record(carrier, index as u32 + 2, 0.4 + 0.1 * index as f32))
            .collect();
        let table = SurfaceCarrierGpuTable::from_records(&records).expect("table");
        table.validate().unwrap();
        assert_eq!(table.bytes().len(), SURFACE_CARRIER_KIND_COUNT * SURFACE_CARRIER_GPU_ROW_BYTES);
        for (index, carrier) in SurfaceCarrier::ALL.into_iter().enumerate() {
            let record = &records[index];
            let row = table.row(carrier);
            assert_eq!(row.carrier(), Some(carrier));
            assert_eq!(row.identity[0], u32::from(carrier.rank()));
            assert_eq!(row.identity[1], 1, "registered row is enabled");
            assert_eq!(row.parity(), 0);
            assert!(row.enabled());
            assert_eq!(row.is_observed_carrier_class(), carrier.is_observed_carrier());
            assert_eq!(row.material(), record.material);
            assert_eq!(row.form_id(), record.form.form);
            assert_eq!(row.form_seed(), record.form.seed);
            assert_eq!(row.confidence(), record.confidence);
            assert_eq!(row.digest(), record.support_digest());
            assert_eq!(row.primitive(), record.primitive);
            assert_eq!(row.provenance(), Some(record.joined_provenance().unwrap()));
            assert_eq!(row.support_key(), Some(record.support_key()));
        }
        // Input order is not part of the projection.
        let mut reversed = records.clone();
        reversed.reverse();
        assert_eq!(SurfaceCarrierGpuTable::from_records(&reversed).unwrap(), table);
        // Bytes are deterministic and sensitive to any row field.
        let mut changed = table.clone();
        changed.set_enabled(SurfaceCarrier::HolonFieldDda, false);
        assert_ne!(changed.bytes(), table.bytes());
        assert!(!changed.enabled(SurfaceCarrier::HolonFieldDda));
        // Hit parity/digest/provenance propagate verbatim (front vs back ray).
        let record = &records[SurfaceCarrier::ObservedMeshLeaf.rank() as usize];
        let front_hit = record.to_hit(ray().direction).unwrap();
        assert_eq!(front_hit.parity, 0);
        let front = SurfaceCarrierGpu::from_hit(&front_hit, true).unwrap();
        assert_eq!(front.parity(), 0);
        assert_eq!(front.digest(), front_hit.support_digest);
        assert_eq!(front.provenance(), Some(front_hit.provenance));
        assert_eq!(front.confidence(), front_hit.confidence);
        assert_eq!(front.material(), front_hit.material);
        assert_eq!(front.form_id(), front_hit.form.form);
        let back_dir = [0.0, 0.0, -1.0];
        let back_hit = record.to_hit(back_dir).unwrap();
        assert_eq!(back_hit.parity, 1);
        let back = SurfaceCarrierGpu::from_hit(&back_hit, true).unwrap();
        assert_eq!(back.parity(), 1);
        assert_eq!(back.digest(), front.digest());
        assert_eq!(back.provenance(), front.provenance());
        // Table from hits respects the enabled mask per kind.
        let hits = vec![front_hit, back_hit];
        let mut enabled = [true; SURFACE_CARRIER_KIND_COUNT];
        enabled[SurfaceCarrier::ObservedMeshLeaf.rank() as usize] = false;
        let hit_table = SurfaceCarrierGpuTable::from_hits(&hits, enabled).unwrap();
        assert!(!hit_table.enabled(SurfaceCarrier::ObservedMeshLeaf));
        assert_eq!(hit_table.row(SurfaceCarrier::ObservedMeshLeaf).digest(), front_hit.support_digest);
    }

    #[test]
    fn gpu_carrier_registry_rejects_bypass_and_inferred_on_observed() {
        let observed = kind_record(SurfaceCarrier::ObservedMeshLeaf, 4, 0.8);
        let mut tampered = observed.clone();
        tampered.carrier_provenance = ProvenanceRecord::inferred_closure(0);
        let error = SurfaceCarrierGpu::from_record(&tampered, true).unwrap_err();
        assert!(error.contains("observed carrier"), "{error}");
        assert!(error.contains("inferred-on-observed"), "{error}");
        let error = SurfaceCarrierGpuTable::from_records(&[tampered]).unwrap_err();
        assert!(error.contains("surface carrier record 0"), "{error}");
        let mut inferred_claiming_observed = observed.clone();
        inferred_claiming_observed.carrier = SurfaceCarrier::HolonFieldDda;
        inferred_claiming_observed.carrier_provenance = ProvenanceRecord::inferred_closure(0);
        let error = SurfaceCarrierGpu::from_record(&inferred_claiming_observed, true)
            .expect_err("inferred carrier with observed form must be refused");
        assert!(error.contains("inferred-on-observed"), "{error}");
        // Raw disabled placeholder is valid, but a hand-edited provenance code
        // or digest cannot pass validation.
        let mut row = SurfaceCarrierGpu::disabled(SurfaceCarrier::ImplicitShell);
        row.validate().unwrap();
        row.provenance[0] = 99;
        assert!(row.validate().is_err());
        let mut bad_digest = SurfaceCarrierGpu::disabled(SurfaceCarrier::ImplicitShell);
        bad_digest.digest_lo[0] ^= 0xFFFF_FFFF;
        assert!(bad_digest.validate().is_err());
        let holon_row = SurfaceCarrierGpu::disabled(SurfaceCarrier::HolonFieldDda);
        let mut table = SurfaceCarrierGpuTable::new();
        table.set_row(holon_row).unwrap();
        assert_eq!(table.row(SurfaceCarrier::HolonFieldDda), &holon_row);
        // Feeding a row through a mismatched slot is caught by table validate.
        let mut manual = SurfaceCarrierGpuTable::new();
        manual.rows[0] = SurfaceCarrierGpu::disabled(SurfaceCarrier::HolonFieldDda);
        assert!(manual.validate().is_err());
    }

    #[test]
    fn origin_and_producer_codes_match_the_join_law() {
        for origin in [
            Origin::Observed,
            Origin::Mirrored,
            Origin::Inferred,
            Origin::Hypothesized,
            Origin::Relit,
            Origin::Hybrid,
            Origin::Imported,
            Origin::NewInstance,
            Origin::Unsupported,
            Origin::Unknown,
        ] {
            let code = origin_code(origin);
            assert_eq!(origin_from_code(code), Some(origin));
            assert_eq!(origin_code_writes_evidence(code), origin.writes_evidence());
            assert_eq!(origin_code_rank(code), origin.rank());
        }
        for producer in [
            ProducerRelation::ObservedEvidence,
            ProducerRelation::SeedContact,
            ProducerRelation::InferredClosure,
            ProducerRelation::TemplateGrammar,
            ProducerRelation::ObserverViewport,
            ProducerRelation::ObserverHeld,
        ] {
            let code = producer_code(producer);
            assert_eq!(producer_from_code(code), Some(producer));
        }
        assert_eq!(origin_from_code(99), None);
        assert_eq!(producer_from_code(99), None);
    }
}
