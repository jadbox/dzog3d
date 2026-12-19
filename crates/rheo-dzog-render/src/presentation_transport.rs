//! Shared presentation transport for observer/UI screen layers, world
//! billboards and dynamic process metadata (F3.3/F5.1).
//!
//! HUD/overlay/capsules/billboards all compose through one explicit record:
//! normalized rect or support identity, RGBA/texture or primitive payload,
//! alpha, `CompositionRelation`, provenance and `SurfaceForm`. Observer/UI
//! layers never write world evidence or read observed world radiance pages;
//! world billboards join carrier and form provenance so an inferred record can
//! never claim an observed page.

use rheo_dzog::observed_world::{AppearanceFace, AppearanceRecord};
use rheo_dzog::process::{CompositionRelation, ProcessRecord};
use rheo_dzog::provenance::{Origin, ProducerRelation, ProvenanceRecord};
use rheo_dzog::surface_form::SurfaceForm;

use crate::room::{
    BillboardSprite, FIELD_ATLAS_SLOTS, MAX_CAPSULES, MAX_PANELS, MAX_SPHERES,
    SURFACE_ATLAS_NONE,
};
use crate::surface_query::{join_provenance, origin_code, producer_code};

/// Bounded screen-layer upload count.
pub const MAX_SCREEN_LAYERS: usize = 64;
/// Bounded presented billboard upload count.
pub const MAX_PRESENTED_BILLBOARDS: usize = 256;
/// Maximum single screen-layer width/height accepted by the CPU transport.
pub const MAX_SCREEN_LAYER_DIMENSION: u32 = 4096;

/// Primitive kind codes for the bounded dynamic process metadata table.
pub const PROCESS_PRIMITIVE_CAPSULE: u32 = 0;
pub const PROCESS_PRIMITIVE_SPHERE: u32 = 1;
pub const PROCESS_PRIMITIVE_PANEL: u32 = 2;
/// Bounded process metadata table: capsules + spheres + panels.
pub const PROCESS_METADATA_SLOTS: usize =
    MAX_CAPSULES + MAX_SPHERES + MAX_PANELS;
/// Byte size of one GPU process metadata row: three `vec4<u32>` (48 bytes).
pub const PROCESS_METADATA_ROW_BYTES: usize = 48;
/// Sentinel slot for "no process metadata record".
pub const PROCESS_METADATA_NONE: u32 = u32::MAX;

/// Explicit composition relation codes shared with WGSL and the renderer.
pub const COMPOSITION_OPAQUE: u32 = 0;
pub const COMPOSITION_CUTOUT: u32 = 1;
pub const COMPOSITION_BLEND: u32 = 2;
pub const COMPOSITION_ADDITIVE: u32 = 3;

pub const fn composition_code(relation: CompositionRelation) -> u32 {
    match relation {
        CompositionRelation::Opaque => COMPOSITION_OPAQUE,
        CompositionRelation::Cutout => COMPOSITION_CUTOUT,
        CompositionRelation::Blend => COMPOSITION_BLEND,
        CompositionRelation::Additive => COMPOSITION_ADDITIVE,
    }
}

pub const fn composition_index(relation: CompositionRelation) -> usize {
    composition_code(relation) as usize
}

pub const fn composition_from_code(code: u32) -> Option<CompositionRelation> {
    Some(match code {
        COMPOSITION_OPAQUE => CompositionRelation::Opaque,
        COMPOSITION_CUTOUT => CompositionRelation::Cutout,
        COMPOSITION_BLEND => CompositionRelation::Blend,
        COMPOSITION_ADDITIVE => CompositionRelation::Additive,
        _ => return None,
    })
}

fn observer_producer(producer: ProducerRelation) -> bool {
    matches!(
        producer,
        ProducerRelation::ObserverViewport | ProducerRelation::ObserverHeld
    )
}

fn valid_observer_provenance(provenance: ProvenanceRecord) -> Result<(), String> {
    if provenance.origin.writes_evidence() {
        if !observer_producer(provenance.producer) {
            return Err(format!(
                "observer/UI presentation layer cannot claim world observed radiance \
                 (origin {:?}, producer {})",
                provenance.origin,
                provenance.producer.label()
            ));
        }
        if provenance.origin == Origin::Observed {
            // Observer producers are a lawful observed pair for observer-attached
            // presentation, even though the generic provenance law reserves
            // `ObserverViewport`/`ObserverHeld` for observer attachment.
            return Ok(());
        }
    }
    provenance.validate()
}

fn form_is_isolated(form: &SurfaceForm) -> bool {
    form.appearance.face == AppearanceFace::Reflectance
        && form.observed_page_slot().is_none()
        && form.appearance.coverage <= 0.0
        && form.appearance.atlas_slot == 0
}

fn validate_isolated_form(form: &SurfaceForm, context: &str) -> Result<(), String> {
    form.validate()
        .map_err(|error| format!("{context} surface form: {error}"))?;
    if form.provenance.origin.writes_evidence()
        && !observer_producer(form.provenance.producer)
    {
        return Err(format!(
            "{context}: observer/UI form cannot claim world observed radiance"
        ));
    }
    if !form_is_isolated(form) {
        return Err(format!(
            "{context}: observer/UI form cannot carry an observed radiance face or page"
        ));
    }
    Ok(())
}

/// Neutral isolated reflectance form for presentation records with no compiled
/// form yet. It owns no observed page or radiance face; provenance is carried
/// verbatim and validated by the consuming presentation law.
pub fn presentation_form_placeholder(
    provenance: ProvenanceRecord,
    form: u32,
    emission: f32,
) -> Result<SurfaceForm, String> {
    let value = SurfaceForm {
        albedo: [0.35, 0.33, 0.30],
        roughness: 0.70,
        metallic: 0.0,
        emission: emission.max(0.0),
        form,
        form_scale: 0.5,
        spatial: rheo_dzog::observed_world::SpatialFormStats {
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
        appearance: AppearanceRecord::observed_reflectance(0.0, 0),
        coverage: 0.0,
        confidence: 0.5,
        seed: 0x9e37_79b9u32.wrapping_mul(form.wrapping_add(1)),
        provenance,
    };
    value.validate()?;
    Ok(value)
}

/// One observer/UI screen layer: normalized `[x0, y0, x1, y1]` rect
/// (top-left origin), RGBA8 source, alpha, composition relation, provenance and
/// compiled `SurfaceForm`/material record. It is composited over the final
/// viewer image by the shared presentation transport; it never enters world
/// radiance, GI, depth or observed pages.
#[derive(Clone, Debug, PartialEq)]
pub struct ScreenLayer {
    /// Normalized `[x0, y0, x1, y1]`, origin top-left.
    pub rect: [f32; 4],
    pub width: u32,
    pub height: u32,
    /// Row-major RGBA8, `width * height * 4` bytes.
    pub rgba: Vec<u8>,
    /// Whole-layer alpha in `[0, 1]`.
    pub alpha: f32,
    pub composition: CompositionRelation,
    pub provenance: ProvenanceRecord,
    pub form: SurfaceForm,
    /// Optional process id linking this layer to the one process clock.
    pub process_id: u32,
}

impl ScreenLayer {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        rect: [f32; 4],
        width: u32,
        height: u32,
        rgba: Vec<u8>,
        alpha: f32,
        composition: CompositionRelation,
        provenance: ProvenanceRecord,
        form: SurfaceForm,
    ) -> Result<Self, String> {
        let layer = Self {
            rect,
            width,
            height,
            rgba,
            alpha,
            composition,
            provenance,
            form,
            process_id: 0,
        };
        layer.validate()?;
        Ok(layer)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self
            .rect
            .iter()
            .any(|value| !value.is_finite())
            || self.rect[0] < 0.0
            || self.rect[1] < 0.0
            || self.rect[2] > 1.0
            || self.rect[3] > 1.0
            || self.rect[2] <= self.rect[0]
            || self.rect[3] <= self.rect[1]
        {
            return Err("screen layer rect must be normalized [x0,y0,x1,y1] with x1>x0, y1>y0".into());
        }
        if self.width == 0
            || self.height == 0
            || self.width > MAX_SCREEN_LAYER_DIMENSION
            || self.height > MAX_SCREEN_LAYER_DIMENSION
        {
            return Err("screen layer dimensions are invalid".into());
        }
        let expected = (self.width as usize)
            .checked_mul(self.height as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or_else(|| "screen layer dimensions overflow".to_string())?;
        if self.rgba.len() != expected {
            return Err(format!(
                "screen layer has {} rgba bytes, expected {expected}",
                self.rgba.len()
            ));
        }
        if !self.alpha.is_finite() || !(0.0..=1.0).contains(&self.alpha) {
            return Err("screen layer alpha is invalid".into());
        }
        valid_observer_provenance(self.provenance)
            .map_err(|error| format!("screen layer provenance: {error}"))?;
        validate_isolated_form(&self.form, "screen layer")?;
        Ok(())
    }
}

/// One world-space presented billboard: the sprite plus its presentation
/// record. World-only: observer producers belong in [`ScreenLayer`].
#[derive(Clone, Debug, PartialEq)]
pub struct PresentedBillboard {
    pub sprite: BillboardSprite,
    pub alpha: f32,
    pub composition: CompositionRelation,
    pub provenance: ProvenanceRecord,
    pub form: SurfaceForm,
    /// Optional process id linking this billboard to the one process clock.
    pub process_id: u32,
}

impl PresentedBillboard {
    pub fn new(
        sprite: BillboardSprite,
        alpha: f32,
        composition: CompositionRelation,
        provenance: ProvenanceRecord,
        form: SurfaceForm,
    ) -> Result<Self, String> {
        let billboard = Self {
            sprite,
            alpha,
            composition,
            provenance,
            form,
            process_id: 0,
        };
        billboard.validate()?;
        Ok(billboard)
    }

    /// Compatibility constructor for the legacy `set_billboards` API: the
    /// caller supplies only a sprite, so provenance defaults to an inferred
    /// continuation with an isolated reflectance form (no observed page).
    pub fn legacy(sprite: BillboardSprite) -> Result<Self, String> {
        let provenance = ProvenanceRecord::inferred_closure(0);
        let form = presentation_form_placeholder(provenance, 0, 0.0)
            .map_err(|error| format!("legacy billboard form: {error}"))?;
        Self::new(
            sprite,
            1.0,
            CompositionRelation::Blend,
            provenance,
            form,
        )
    }

    pub fn validate(&self) -> Result<(), String> {
        let sprite = &self.sprite;
        if sprite.position.iter().any(|value| !value.is_finite())
            || sprite.width_px == 0
            || sprite.height_px == 0
            || !sprite.width.is_finite()
            || sprite.width <= 0.0
            || !sprite.height.is_finite()
            || sprite.height <= 0.0
            || sprite.up.iter().any(|value| !value.is_finite())
        {
            return Err("presented billboard geometry is invalid".into());
        }
        let up_len2 = sprite.up[0] * sprite.up[0]
            + sprite.up[1] * sprite.up[1]
            + sprite.up[2] * sprite.up[2];
        if up_len2 <= 1.0e-12 {
            return Err("presented billboard up vector is zero".into());
        }
        let expected = sprite
            .width_px
            .checked_mul(sprite.height_px)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or_else(|| "presented billboard dimensions overflow".to_string())?;
        if sprite.rgba.len() != expected {
            return Err(format!(
                "presented billboard has {} rgba bytes, expected {expected}",
                sprite.rgba.len()
            ));
        }
        if !self.alpha.is_finite() || !(0.0..=1.0).contains(&self.alpha) {
            return Err("presented billboard alpha is invalid".into());
        }
        if observer_producer(self.provenance.producer) {
            return Err(
                "presented billboard is world-only; observer layers belong in ScreenLayer".into(),
            );
        }
        self.provenance.validate()?;
        self.form.validate()?;
        let joined = join_provenance(self.provenance, self.form.provenance)?;
        if !joined.origin.writes_evidence() && !form_is_isolated(&self.form) {
            return Err(
                "inferred presented billboard cannot read observed radiance or pages".into(),
            );
        }
        Ok(())
    }
}

/// Primitive kind carried by one dynamic process metadata record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProcessPrimitiveKind {
    Capsule,
    Sphere,
    Panel,
}

impl ProcessPrimitiveKind {
    pub const fn code(self) -> u32 {
        match self {
            Self::Capsule => PROCESS_PRIMITIVE_CAPSULE,
            Self::Sphere => PROCESS_PRIMITIVE_SPHERE,
            Self::Panel => PROCESS_PRIMITIVE_PANEL,
        }
    }

    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            PROCESS_PRIMITIVE_CAPSULE => Self::Capsule,
            PROCESS_PRIMITIVE_SPHERE => Self::Sphere,
            PROCESS_PRIMITIVE_PANEL => Self::Panel,
            _ => return None,
        })
    }

    pub const fn capacity(self) -> u32 {
        match self {
            Self::Capsule => MAX_CAPSULES as u32,
            Self::Sphere => MAX_SPHERES as u32,
            Self::Panel => MAX_PANELS as u32,
        }
    }

    pub const fn base_slot(self) -> u32 {
        match self {
            Self::Capsule => 0,
            Self::Sphere => MAX_CAPSULES as u32,
            Self::Panel => (MAX_CAPSULES + MAX_SPHERES) as u32,
        }
    }

    pub const fn slot(self, index: u32) -> u32 {
        self.base_slot() + index
    }
}

/// One process metadata record for a dynamic capsule, sphere or panel. The
/// table slot is derived from `(kind, index)` and matches the renderer's
/// dynamic upload arrays; existing `RoomScene` capsules/spheres/panels remain
/// the rendering compatibility path.
#[derive(Clone, Debug, PartialEq)]
pub struct ProcessPresentationRecord {
    pub process_id: u32,
    pub kind: ProcessPrimitiveKind,
    /// Index into the matching `RoomScene` array (capsule/sphere/panel).
    pub index: u32,
    pub material: u16,
    pub alpha: f32,
    pub composition: CompositionRelation,
    pub provenance: ProvenanceRecord,
    pub observer_attached: bool,
    pub form: SurfaceForm,
}

impl ProcessPresentationRecord {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        process_id: u32,
        kind: ProcessPrimitiveKind,
        index: u32,
        material: u16,
        alpha: f32,
        composition: CompositionRelation,
        provenance: ProvenanceRecord,
        observer_attached: bool,
        form: SurfaceForm,
    ) -> Result<Self, String> {
        let record = Self {
            process_id,
            kind,
            index,
            material,
            alpha,
            composition,
            provenance,
            observer_attached,
            form,
        };
        record.validate()?;
        Ok(record)
    }

    /// Convert one `rheo_dzog::process::ProcessRecord` into the dynamic
    /// metadata record for its primitive kind/index. A missing compiled form
    /// uses the neutral isolated placeholder carrying the process provenance.
    pub fn from_process(
        process: &ProcessRecord,
        kind: ProcessPrimitiveKind,
        index: u32,
    ) -> Result<Self, String> {
        let form = match process.surface_form {
            Some(form) => form,
            None => presentation_form_placeholder(
                process.provenance,
                process.form,
                process.emission,
            )
            .map_err(|error| format!("process form placeholder: {error}"))?,
        };
        Self::new(
            process.id,
            kind,
            index,
            process.material,
            process.alpha,
            process.composition,
            process.provenance,
            process.observer_attached,
            form,
        )
    }

    pub fn slot(&self) -> u32 {
        self.kind.slot(self.index)
    }

    pub fn writes_world_evidence(&self) -> bool {
        !self.observer_attached && self.provenance.origin.writes_evidence()
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.index >= self.kind.capacity() {
            return Err(format!(
                "process metadata {} index {} is out of bounds",
                match self.kind {
                    ProcessPrimitiveKind::Capsule => "capsule",
                    ProcessPrimitiveKind::Sphere => "sphere",
                    ProcessPrimitiveKind::Panel => "panel",
                },
                self.index
            ));
        }
        if !self.alpha.is_finite() || !(0.0..=1.0).contains(&self.alpha) {
            return Err("process metadata alpha is invalid".into());
        }
        self.form.validate()?;
        if self.observer_attached {
            valid_observer_provenance(self.provenance)
                .map_err(|error| format!("observer process provenance: {error}"))?;
            validate_isolated_form(&self.form, "observer process")?;
        } else {
            if observer_producer(self.provenance.producer) {
                return Err(
                    "world process cannot carry an observer-attached producer".into(),
                );
            }
            self.provenance.validate()?;
            let joined = join_provenance(self.provenance, self.form.provenance)?;
            if !joined.origin.writes_evidence() && !form_is_isolated(&self.form) {
                return Err(
                    "inferred process metadata cannot read observed radiance or pages".into(),
                );
            }
        }
        Ok(())
    }
}

/// One GPU process metadata row (48 bytes, three `vec4<u32>`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ProcessMetadataGpu {
    /// `[process_id, kind, index, flags]`: bit0 present, bit1 observer_attached,
    /// bit2 writes_world_evidence.
    pub identity: [u32; 4],
    /// `[origin_code, producer_code, generation, composition_code]`.
    pub provenance: [u32; 4],
    /// `[material, form, field_tile, alpha.to_bits()]`.
    pub surface: [u32; 4],
}

const PROCESS_FLAG_PRESENT: u32 = 1 << 0;
const PROCESS_FLAG_OBSERVER: u32 = 1 << 1;
const PROCESS_FLAG_WRITES_WORLD: u32 = 1 << 2;
const PROCESS_FLAG_MASK: u32 =
    PROCESS_FLAG_PRESENT | PROCESS_FLAG_OBSERVER | PROCESS_FLAG_WRITES_WORLD;

impl ProcessMetadataGpu {
    pub fn disabled(kind: ProcessPrimitiveKind, index: u32) -> Self {
        Self {
            identity: [u32::MAX, kind.code(), index, 0],
            provenance: [0; 4],
            surface: [u16::MAX as u32, 0, SURFACE_ATLAS_NONE, 0.0f32.to_bits()],
        }
    }

    pub fn from_record(record: &ProcessPresentationRecord) -> Result<Self, String> {
        record.validate()?;
        let writes_world = record.writes_world_evidence();
        let tile = if writes_world && record.form.provenance.origin.writes_evidence() {
            match record.form.observed_page_slot() {
                Some(tile) if (tile as usize) < FIELD_ATLAS_SLOTS => u32::from(tile),
                _ => SURFACE_ATLAS_NONE,
            }
        } else {
            SURFACE_ATLAS_NONE
        };
        let row = Self {
            identity: [
                record.process_id,
                record.kind.code(),
                record.index,
                PROCESS_FLAG_PRESENT
                    | if record.observer_attached {
                        PROCESS_FLAG_OBSERVER
                    } else {
                        0
                    }
                    | if writes_world {
                        PROCESS_FLAG_WRITES_WORLD
                    } else {
                        0
                    },
            ],
            provenance: [
                origin_code(record.provenance.origin),
                producer_code(record.provenance.producer),
                record.provenance.generation,
                composition_code(record.composition),
            ],
            surface: [
                u32::from(record.material),
                record.form.form,
                tile,
                record.alpha.to_bits(),
            ],
        };
        row.validate()?;
        Ok(row)
    }

    pub fn present(&self) -> bool {
        self.identity[3] & PROCESS_FLAG_PRESENT != 0
    }

    pub fn process_id(&self) -> u32 {
        self.identity[0]
    }

    pub fn kind(&self) -> Option<ProcessPrimitiveKind> {
        ProcessPrimitiveKind::from_code(self.identity[1])
    }

    pub fn index(&self) -> u32 {
        self.identity[2]
    }

    pub fn observer_attached(&self) -> bool {
        self.identity[3] & PROCESS_FLAG_OBSERVER != 0
    }

    pub fn writes_world_evidence(&self) -> bool {
        self.identity[3] & PROCESS_FLAG_WRITES_WORLD != 0
    }

    pub fn provenance(&self) -> Option<ProvenanceRecord> {
        let origin = crate::surface_query::origin_from_code(self.provenance[0])?;
        let producer = crate::surface_query::producer_from_code(self.provenance[1])?;
        Some(ProvenanceRecord::new(
            origin,
            producer,
            self.provenance[2],
        ))
    }

    pub fn composition(&self) -> Option<CompositionRelation> {
        composition_from_code(self.provenance[3])
    }

    pub fn material(&self) -> u32 {
        self.surface[0]
    }

    pub fn form_id(&self) -> u32 {
        self.surface[1]
    }

    pub fn field_tile(&self) -> u32 {
        self.surface[2]
    }

    pub fn alpha(&self) -> f32 {
        f32::from_bits(self.surface[3])
    }

    pub fn validate(&self) -> Result<(), String> {
        let kind = self
            .kind()
            .ok_or_else(|| "process metadata primitive kind is invalid".to_string())?;
        if self.index() >= kind.capacity() {
            return Err("process metadata index is out of bounds".into());
        }
        if self.identity[3] & !PROCESS_FLAG_MASK != 0 {
            return Err("process metadata flags are invalid".into());
        }
        if !self.present() {
            return Err("process metadata row is not present".into());
        }
        let provenance = self
            .provenance()
            .ok_or_else(|| "process metadata provenance code is invalid".to_string())?;
        if self.observer_attached() {
            valid_observer_provenance(provenance)?;
        } else {
            if observer_producer(provenance.producer) {
                return Err("world process metadata has an observer producer".into());
            }
            provenance.validate()?;
        }
        let expected_world = !self.observer_attached() && provenance.origin.writes_evidence();
        if self.writes_world_evidence() != expected_world {
            return Err("process metadata world evidence flag is inconsistent".into());
        }
        if self.composition().is_none() {
            return Err("process metadata composition code is invalid".into());
        }
        let alpha = self.alpha();
        if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
            return Err("process metadata alpha is invalid".into());
        }
        let tile = self.field_tile();
        if tile != SURFACE_ATLAS_NONE {
            if tile as usize >= FIELD_ATLAS_SLOTS {
                return Err("process metadata field tile is out of bounds".into());
            }
            if !self.writes_world_evidence() || !provenance.origin.writes_evidence() {
                return Err(
                    "inferred/observer process metadata cannot claim an observed field tile".into(),
                );
            }
        }
        Ok(())
    }
}

/// Fixed bounded dynamic process metadata table uploaded to `room.wgsl`
/// binding 67. Slot order is capsule indices, sphere indices, then panel
/// indices.
#[derive(Clone, Debug, PartialEq)]
pub struct ProcessMetadataGpuTable {
    rows: Vec<ProcessMetadataGpu>,
}

impl Default for ProcessMetadataGpuTable {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessMetadataGpuTable {
    pub fn new() -> Self {
        let mut rows = Vec::with_capacity(PROCESS_METADATA_SLOTS);
        for kind in [
            ProcessPrimitiveKind::Capsule,
            ProcessPrimitiveKind::Sphere,
            ProcessPrimitiveKind::Panel,
        ] {
            for index in 0..kind.capacity() {
                rows.push(ProcessMetadataGpu::disabled(kind, index));
            }
        }
        debug_assert_eq!(rows.len(), PROCESS_METADATA_SLOTS);
        Self { rows }
    }

    pub fn rows(&self) -> &[ProcessMetadataGpu] {
        &self.rows
    }

    pub fn row(&self, slot: usize) -> Option<&ProcessMetadataGpu> {
        self.rows.get(slot)
    }

    pub fn from_records(records: &[ProcessPresentationRecord]) -> Result<Self, String> {
        let mut table = Self::new();
        for (index, record) in records.iter().enumerate() {
            let row = ProcessMetadataGpu::from_record(record)
                .map_err(|error| format!("process metadata record {index}: {error}"))?;
            let slot = record.slot() as usize;
            if slot >= PROCESS_METADATA_SLOTS {
                return Err(format!("process metadata record {index}: slot out of bounds"));
            }
            if table.rows[slot].present() {
                return Err(format!(
                    "process metadata record {index}: duplicate slot {slot} for {:?} {}",
                    record.kind, record.index
                ));
            }
            table.rows[slot] = row;
        }
        table.validate()?;
        Ok(table)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.rows.len() != PROCESS_METADATA_SLOTS {
            return Err("process metadata table length mismatch".into());
        }
        for (slot, row) in self.rows.iter().enumerate() {
            let Some(kind) = row.kind() else {
                return Err(format!("process metadata slot {slot} kind is invalid"));
            };
            let expected_index = slot as u32 - kind.base_slot();
            if slot < kind.base_slot() as usize
                || expected_index >= kind.capacity()
                || row.index() != expected_index
            {
                return Err(format!(
                    "process metadata slot {slot} does not match its primitive index"
                ));
            }
            if row.present() {
                row.validate()
                    .map_err(|error| format!("process metadata slot {slot}: {error}"))?;
            } else if row.identity[3] != 0 {
                return Err(format!("process metadata slot {slot} has stale flags"));
            }
        }
        Ok(())
    }

    pub fn bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.rows)
    }

    pub fn upload_bytes(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        Ok(self.bytes().to_vec())
    }
}

/// Result of the CPU reference presentation composite. `observer_layer_bit`
/// is the presentation provenance channel: true where an observer/UI layer
/// painted, never the world radiance provenance channel.
#[derive(Clone, Debug, PartialEq)]
pub struct ScreenComposite {
    pub rgba: Vec<[u8; 4]>,
    pub observer_layer_bit: Vec<bool>,
}

fn blend_over(dst: [u8; 4], src: [u8; 4], alpha: f32) -> [u8; 4] {
    let a = (f32::from(src[3]) / 255.0) * alpha.clamp(0.0, 1.0);
    let inv = 1.0 - a;
    let channel = |s: u8, d: u8| -> u8 {
        ((f32::from(s) * a) + (f32::from(d) * inv))
            .round()
            .clamp(0.0, 255.0) as u8
    };
    let out_a = a + (f32::from(dst[3]) / 255.0) * inv;
    [
        channel(src[0], dst[0]),
        channel(src[1], dst[1]),
        channel(src[2], dst[2]),
        (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

/// CPU reference for the shared screen compositor. Layers are applied in
/// input order; `Cutout` discards below half alpha, `Blend` alpha-blends,
/// `Additive` adds premultiplied radiance, `Opaque` replaces. Observer pixels
/// set only `observer_layer_bit`; world pixels are never touched.
pub fn composite_screen_layers(
    base: &[[u8; 4]],
    width: usize,
    height: usize,
    layers: &[ScreenLayer],
) -> Result<ScreenComposite, String> {
    if width == 0 || height == 0 {
        return Err("screen composite dimensions must be non-zero".into());
    }
    if base.len() != width * height {
        return Err(format!(
            "screen composite base has {} pixels, expected {}",
            base.len(),
            width * height
        ));
    }
    if layers.len() > MAX_SCREEN_LAYERS {
        return Err(format!(
            "screen layer count {} exceeds {MAX_SCREEN_LAYERS}",
            layers.len()
        ));
    }
    for (index, layer) in layers.iter().enumerate() {
        layer
            .validate()
            .map_err(|error| format!("screen layer {index}: {error}"))?;
    }
    let mut rgba = base.to_vec();
    let mut observer_layer_bit = vec![false; width * height];
    for layer in layers {
        if layer.alpha <= 0.0 {
            continue;
        }
        let x0 = (layer.rect[0] * width as f32).floor().max(0.0) as usize;
        let y0 = (layer.rect[1] * height as f32).floor().max(0.0) as usize;
        let x1 = ((layer.rect[2] * width as f32).ceil() as usize).min(width);
        let y1 = ((layer.rect[3] * height as f32).ceil() as usize).min(height);
        for y in y0..y1 {
            let v = ((y as f32 + 0.5) / height as f32 - layer.rect[1])
                / (layer.rect[3] - layer.rect[1]);
            let sy = ((v.clamp(0.0, 1.0) * layer.height as f32) as usize).min(layer.height as usize - 1);
            for x in x0..x1 {
                let u = ((x as f32 + 0.5) / width as f32 - layer.rect[0])
                    / (layer.rect[2] - layer.rect[0]);
                let sx = ((u.clamp(0.0, 1.0) * layer.width as f32) as usize)
                    .min(layer.width as usize - 1);
                let src = (sy * layer.width as usize + sx) * 4;
                let src_rgba = [
                    layer.rgba[src],
                    layer.rgba[src + 1],
                    layer.rgba[src + 2],
                    layer.rgba[src + 3],
                ];
                let effective = (f32::from(src_rgba[3]) / 255.0) * layer.alpha;
                if layer.composition == CompositionRelation::Cutout && effective < 0.5 {
                    continue;
                }
                let index = y * width + x;
                let dst = rgba[index];
                let out = match layer.composition {
                    CompositionRelation::Opaque => [
                        src_rgba[0],
                        src_rgba[1],
                        src_rgba[2],
                        (effective * 255.0).round().clamp(0.0, 255.0) as u8,
                    ],
                    CompositionRelation::Cutout | CompositionRelation::Blend => {
                        blend_over(dst, src_rgba, layer.alpha)
                    }
                    CompositionRelation::Additive => {
                        let a = effective;
                        let add = |s: u8, d: u8| -> u8 {
                            (f32::from(d) + f32::from(s) * a)
                                .round()
                                .clamp(0.0, 255.0) as u8
                        };
                        [
                            add(src_rgba[0], dst[0]),
                            add(src_rgba[1], dst[1]),
                            add(src_rgba[2], dst[2]),
                            add(src_rgba[3], dst[3]),
                        ]
                    }
                };
                rgba[index] = out;
                observer_layer_bit[index] = true;
            }
        }
    }
    Ok(ScreenComposite {
        rgba,
        observer_layer_bit,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_dzog::observed_world::{AppearanceRecord, SpatialFormStats};
    use rheo_dzog::provenance::ProducerRelation;

    fn isolated_form(provenance: ProvenanceRecord) -> SurfaceForm {
        SurfaceForm {
            albedo: [0.4, 0.35, 0.3],
            roughness: 0.6,
            metallic: 0.0,
            emission: 0.0,
            form: 3,
            form_scale: 0.5,
            spatial: SpatialFormStats {
                band_energy: [0.25; 4],
                orientation_anisotropy: 0.0,
                edge_density: 0.1,
                contrast: 0.2,
                periodicity_scale: 0.3,
                component_size_mean: 0.2,
                relief: 0.3,
                roughness: 0.6,
            },
            order: Default::default(),
            order_style: Default::default(),
            appearance: AppearanceRecord::observed_reflectance(0.0, 0),
            coverage: 0.0,
            confidence: 0.5,
            seed: 9,
            provenance,
        }
    }

    fn observed_world_form() -> SurfaceForm {
        let mut form = isolated_form(ProvenanceRecord::new(
            Origin::Observed,
            ProducerRelation::ObservedEvidence,
            1,
        ));
        form.appearance = AppearanceRecord::observed_reflectance(0.8, 7);
        form.coverage = 0.8;
        form.confidence = 0.9;
        form
    }

    fn observer_provenance() -> ProvenanceRecord {
        ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObserverViewport, 0)
    }

    fn sprite() -> BillboardSprite {
        BillboardSprite {
            position: [0.0, 1.0, 2.0],
            up: [0.0, 1.0, 0.0],
            width: 1.0,
            height: 1.0,
            width_px: 1,
            height_px: 1,
            rgba: vec![255; 4],
        }
    }

    #[test]
    fn screen_layers_isolate_observer_provenance_and_compose() {
        let layer = ScreenLayer::new(
            [0.0, 0.0, 1.0, 1.0],
            1,
            1,
            vec![200, 100, 50, 255],
            0.5,
            CompositionRelation::Blend,
            observer_provenance(),
            isolated_form(ProvenanceRecord::inferred_closure(0)),
        )
        .expect("valid observer layer");
        assert_eq!(layer.provenance.producer, ProducerRelation::ObserverViewport);
        // Observed world radiance or pages are refused on observer/UI layers.
        let observed_world = ProvenanceRecord::new(
            Origin::Observed,
            ProducerRelation::ObservedEvidence,
            0,
        );
        let error = ScreenLayer::new(
            [0.0, 0.0, 1.0, 1.0],
            1,
            1,
            vec![255; 4],
            1.0,
            CompositionRelation::Blend,
            observed_world,
            isolated_form(ProvenanceRecord::inferred_closure(0)),
        )
        .unwrap_err();
        assert!(error.contains("world observed radiance"), "{error}");
        let mut radiance = isolated_form(ProvenanceRecord::new(
            Origin::Observed,
            ProducerRelation::ObserverViewport,
            0,
        ));
        radiance.appearance.face = AppearanceFace::Radiance;
        let error = ScreenLayer::new(
            [0.0, 0.0, 1.0, 1.0],
            1,
            1,
            vec![255; 4],
            1.0,
            CompositionRelation::Blend,
            observer_provenance(),
            radiance,
        )
        .unwrap_err();
        assert!(error.contains("radiance face"), "{error}");
        // Shared CPU compositor: Blend and Additive compose in order; observer
        // pixels set only the observer-layer bit.
        let base = vec![[10u8, 20, 30, 255]];
        let blend = composite_screen_layers(&base, 1, 1, &[layer]).unwrap();
        assert_eq!(blend.rgba[0], [105, 60, 40, 255]);
        assert_eq!(blend.observer_layer_bit, vec![true]);
        let additive = ScreenLayer::new(
            [0.0, 0.0, 1.0, 1.0],
            1,
            1,
            vec![100, 0, 0, 255],
            1.0,
            CompositionRelation::Additive,
            observer_provenance(),
            isolated_form(ProvenanceRecord::inferred_closure(0)),
        )
        .unwrap();
        let added = composite_screen_layers(&base, 1, 1, &[additive]).unwrap();
        assert_eq!(added.rgba[0], [110, 20, 30, 255]);
        assert!(added.observer_layer_bit[0]);
        // Cutout threshold and alpha=0 are deterministic.
        let cutout = ScreenLayer::new(
            [0.0, 0.0, 1.0, 1.0],
            1,
            1,
            vec![9, 9, 9, 100],
            1.0,
            CompositionRelation::Cutout,
            observer_provenance(),
            isolated_form(ProvenanceRecord::inferred_closure(0)),
        )
        .unwrap();
        assert_eq!(composite_screen_layers(&base, 1, 1, &[cutout]).unwrap().rgba, base);
    }

    #[test]
    fn presented_billboards_gate_observed_inferred_and_reject_observer_layers() {
        let observed_provenance = ProvenanceRecord::new(
            Origin::Observed,
            ProducerRelation::ObservedEvidence,
            1,
        );
        let observed = PresentedBillboard::new(
            sprite(),
            0.75,
            CompositionRelation::Blend,
            observed_provenance,
            observed_world_form(),
        )
        .expect("observed world billboard");
        assert_eq!(observed.alpha, 0.75);
        assert_eq!(observed.composition, CompositionRelation::Blend);
        assert!(observed.provenance.origin.writes_evidence());

        let inferred_provenance = ProvenanceRecord::inferred_closure(0);
        let inferred = PresentedBillboard::new(
            sprite(),
            1.0,
            CompositionRelation::Cutout,
            inferred_provenance,
            isolated_form(inferred_provenance),
        )
        .expect("inferred world billboard");
        assert!(!inferred.provenance.origin.writes_evidence());

        // Inferred carrier borrowing observed form/page is refused.
        let error = PresentedBillboard::new(
            sprite(),
            1.0,
            CompositionRelation::Opaque,
            inferred_provenance,
            observed_world_form(),
        )
        .unwrap_err();
        assert!(error.contains("inferred-on-observed"), "{error}");
        // Explicit inferred form claiming an observed page/radiance is refused.
        let mut borrowed = isolated_form(inferred_provenance);
        borrowed.appearance = AppearanceRecord::observed_reflectance(0.8, 7);
        borrowed.coverage = 0.8;
        let error = PresentedBillboard::new(
            sprite(),
            1.0,
            CompositionRelation::Blend,
            inferred_provenance,
            borrowed,
        )
        .unwrap_err();
        assert!(error.contains("inferred presented billboard"), "{error}");
        // World-only: observer producers are refused.
        let error = PresentedBillboard::new(
            sprite(),
            1.0,
            CompositionRelation::Blend,
            observer_provenance(),
            isolated_form(ProvenanceRecord::inferred_closure(0)),
        )
        .unwrap_err();
        assert!(error.contains("world-only"), "{error}");
        // Legacy wrapper remains accepted for direct callers.
        let legacy = PresentedBillboard::legacy(sprite()).unwrap();
        assert_eq!(legacy.composition, CompositionRelation::Blend);
        assert!(!legacy.provenance.origin.writes_evidence());
    }

    #[test]
    fn process_metadata_channel_carries_provenance_composition_and_isolates_observer() {
        let inferred = ProvenanceRecord::inferred_closure(2);
        let capsule = ProcessPresentationRecord::new(
            7,
            ProcessPrimitiveKind::Capsule,
            3,
            4,
            0.5,
            CompositionRelation::Blend,
            inferred,
            false,
            isolated_form(inferred),
        )
        .expect("world capsule metadata");
        assert_eq!(capsule.slot(), 3);
        let observer = ProcessPresentationRecord::new(
            9,
            ProcessPrimitiveKind::Sphere,
            2,
            1,
            0.25,
            CompositionRelation::Blend,
            observer_provenance(),
            true,
            isolated_form(ProvenanceRecord::inferred_closure(0)),
        )
        .expect("observer sphere metadata");
        assert!(!observer.writes_world_evidence());
        assert_eq!(observer.slot(), (MAX_CAPSULES + 2) as u32);
        let panel = ProcessPresentationRecord::new(
            11,
            ProcessPrimitiveKind::Panel,
            5,
            2,
            1.0,
            CompositionRelation::Opaque,
            inferred,
            false,
            isolated_form(inferred),
        )
        .expect("panel metadata");
        assert_eq!(panel.slot(), (MAX_CAPSULES + MAX_SPHERES + 5) as u32);

        let table =
            ProcessMetadataGpuTable::from_records(&[capsule.clone(), observer, panel]).unwrap();
        table.validate().unwrap();
        assert_eq!(
            table.bytes().len(),
            PROCESS_METADATA_SLOTS * PROCESS_METADATA_ROW_BYTES
        );
        let row = table.row(3).unwrap();
        assert!(row.present());
        assert_eq!(row.process_id(), 7);
        assert_eq!(row.composition(), Some(CompositionRelation::Blend));
        assert_eq!(row.alpha(), 0.5);
        assert_eq!(row.provenance(), Some(inferred));
        assert!(!row.writes_world_evidence());
        let observer_row = table.row(MAX_CAPSULES + 2).unwrap();
        assert!(observer_row.observer_attached());
        assert!(!observer_row.writes_world_evidence());
        assert_eq!(observer_row.field_tile(), SURFACE_ATLAS_NONE);
        // An observer-attached record can never claim observed world radiance.
        let error = ProcessPresentationRecord::new(
            1,
            ProcessPrimitiveKind::Capsule,
            0,
            1,
            1.0,
            CompositionRelation::Blend,
            ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObservedEvidence, 0),
            true,
            isolated_form(ProvenanceRecord::inferred_closure(0)),
        )
        .unwrap_err();
        assert!(error.contains("world observed radiance"), "{error}");
        // Observed world process metadata carries evidence and its tile;
        // observer-attached records never write evidence or carry a tile.
        let observed = ProcessPresentationRecord::new(
            12,
            ProcessPrimitiveKind::Capsule,
            4,
            3,
            1.0,
            CompositionRelation::Opaque,
            ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObservedEvidence, 1),
            false,
            observed_world_form(),
        )
        .unwrap();
        let observed_row = ProcessMetadataGpu::from_record(&observed).unwrap();
        assert!(observed_row.writes_world_evidence());
        assert_eq!(observed_row.field_tile(), 7);
        let table =
            ProcessMetadataGpuTable::from_records(&[observed.clone()]).unwrap();
        table.validate().unwrap();
        assert_eq!(table.row(4).unwrap().field_tile(), 7);
        // Duplicate slot and out-of-bounds indices are refused atomically.
        let duplicate = ProcessPresentationRecord::new(
            8,
            ProcessPrimitiveKind::Capsule,
            3,
            4,
            1.0,
            CompositionRelation::Opaque,
            inferred,
            false,
            isolated_form(inferred),
        )
        .unwrap();
        assert!(ProcessMetadataGpuTable::from_records(&[capsule.clone(), duplicate]).is_err());
        let bad_index = ProcessPresentationRecord::new(
            1,
            ProcessPrimitiveKind::Sphere,
            MAX_SPHERES as u32,
            1,
            1.0,
            CompositionRelation::Opaque,
            inferred,
            false,
            isolated_form(inferred),
        );
        assert!(bad_index.is_err());
        // CPU/GPU row layout is exactly 48 bytes (three vec4<u32>).
        assert_eq!(std::mem::size_of::<ProcessMetadataGpu>(), PROCESS_METADATA_ROW_BYTES);
    }
}
