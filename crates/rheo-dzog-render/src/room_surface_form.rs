use super::*;

/// Bounded surface-form table uploaded to room.wgsl (`SurfaceForm`, binding 44).
/// Bank 0 holds the 256 resident synthetic/observed material slots; bank 1
/// holds exact architecture/object form descriptors (base
/// `SURFACE_FORM_ARCH_BASE`, slot 0 of the bank is the neutral fallback).
/// Values are validated before upload; inferred forms never carry an observed
/// radiance face or atlas page. `appearance.z` packs flags (bit 0 =
/// sample-before-form) with `atlas_owner` in bits 1..=16; `appearance.w` packs
/// mip bias (1/100 level) in bits 0..=15 with `mip_owner` in bits 16..=31.
pub(crate) const fn surface_form_slots() -> usize {
    4096
}
pub const SURFACE_FORM_SLOTS: usize = surface_form_slots();
pub const SURFACE_FORM_ARCH_BASE: usize = 256;
pub const SYNTH_SURFACE_FORM_SLOTS: usize = 256;
pub const SURFACE_FORM_SLOT_BYTES: usize = 432;
pub const SURFACE_FACE_REFLECTANCE: u32 = 0;
pub const SURFACE_FACE_RADIANCE: u32 = 1;
pub const SURFACE_ATLAS_NONE: u32 = u32::MAX;
pub const SURFACE_APPEARANCE_SAMPLE_BEFORE_FORM: u32 = 1;
/// `appearance.z` bits `1..=16` carry the CPU `AppearanceRecord::atlas_owner`.
pub const SURFACE_APPEARANCE_ATLAS_OWNER_SHIFT: u32 = 1;
pub const SURFACE_APPEARANCE_ATLAS_OWNER_MASK: u32 = 0xFFFFu32 << SURFACE_APPEARANCE_ATLAS_OWNER_SHIFT;
/// `appearance.w` low 16 bits are the mip bias in 1/100 levels; high 16 bits
/// carry the CPU `AppearanceRecord::mip_owner`.
pub const SURFACE_APPEARANCE_MIP_OWNER_SHIFT: u32 = 16;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SurfaceFormGpu {
    pub albedo: [f32; 4],
    pub optics: [f32; 4],
    pub bands: [f32; 4],
    pub stats: [f32; 4],
    pub relief: [f32; 4],
    pub seed: [u32; 4],
    pub appearance: [u32; 4],
    pub uv: [f32; 4],
    /// Four measured palette entries: rgb absolute reflectance, a weight.
    pub order_palette: [[f32; 4]; 4],
    /// 4x4 relative-luminance field (rows of four cells, 1.0 = mean).
    pub order_field: [[f32; 4]; 4],
    /// cell_scale x/y, seam_darkening, field_strength.
    pub order_style: [f32; 4],
    /// tone_mix, pattern_gain, texel_mix, organic_scale.
    pub order_style2: [f32; 4],
    /// aspect, stagger, joint half-width, cell size variation.
    pub order_structure: [f32; 4],
    /// block tone variation, within-block texture contrast, course variation,
    /// organic irregularity.
    pub order_texture: [f32; 4],
    /// 8x8 symbolic motif grid packed 4 cell bytes per u32 (16 words):
    /// bits 6..7 class (void/mortar/face/edge), bits 0..3 relative tone.
    pub order_grid: [u32; 16],
    /// Low-order rectified harmonics:
    /// `[[phase_u, phase_v, orientation_cos2, orientation_sin2],
    ///   [harmonic_u, harmonic_v, harmonic_diag, harmonic_fine]]`.
    pub order_harmonics: [[f32; 4]; 2],
    /// `[grid_fill, confidence, tone_contrast, orientation_strength]`.
    pub order_grid_meta: [f32; 4],
}

pub(crate) fn origin_form_code(origin: rheo_dzog::provenance::Origin) -> u32 {
    crate::surface_query::origin_code(origin)
}

pub(crate) fn origin_from_form_code(code: u32) -> Option<rheo_dzog::provenance::Origin> {
    crate::surface_query::origin_from_code(code)
}

impl Default for SurfaceFormGpu {
    fn default() -> Self {
        Self {
            albedo: [0.35, 0.33, 0.30, 0.70],
            optics: [0.0, 0.0, 0.50, 1.0],
            bands: [0.25, 0.25, 0.25, 0.25],
            stats: [0.0, 0.05, 0.10, 0.0],
            relief: [0.45, 0.10, 0.70, 0.0],
            seed: [0, 2, 2, 0],
            appearance: [SURFACE_FACE_REFLECTANCE, SURFACE_ATLAS_NONE, 0, 0],
            uv: [1.0, 1.0, 0.0, 1.0],
            order_palette: [[1.0, 1.0, 1.0, 0.0]; 4],
            order_field: [[1.0; 4]; 4],
            order_style: [1.0, 1.0, 0.72, 1.0],
            order_style2: [0.14, 1.0, 0.0, 0.0],
            order_structure: [0.0; 4],
            order_texture: [0.0; 4],
            order_grid: [0; 16],
            order_harmonics: [[0.0; 4]; 2],
            order_grid_meta: [0.0; 4],
        }
    }
}

impl SurfaceFormGpu {
    pub fn validate(&self) -> Result<(), String> {
        use rheo_dzog::provenance::{Origin, ProducerRelation, ProvenanceRecord};
        let finite = |values: &[f32]| values.iter().all(|value| value.is_finite());
        if !finite(&self.albedo) || self.albedo[..3].iter().any(|v| !(0.0..=1.0).contains(v))
            || !(0.0..=1.0).contains(&self.albedo[3])
        {
            return Err("surface form albedo/roughness is invalid".into());
        }
        if !finite(&self.optics[..3])
            || !(0.0..=1.0).contains(&self.optics[0])
            || self.optics[1] < 0.0
            || self.optics[2] < 0.0
            || !(0.0..=1.0).contains(&self.optics[3])
        {
            return Err("surface form optics is invalid".into());
        }
        if !finite(&self.bands) || self.bands.iter().any(|v| *v < 0.0) {
            return Err("surface form bands are invalid".into());
        }
        if !finite(&self.stats)
            || self.stats[1] < 0.0
            || self.stats[2] < 0.0
            || self.stats[3] < 0.0
        {
            return Err("surface form spatial stats are invalid".into());
        }
        if !finite(&self.relief)
            || self.relief[0] < 0.0
            || !(0.0..=1.0).contains(&self.relief[1])
            || !(0.0..=1.0).contains(&self.relief[2])
            || self.relief[3] < 0.0
        {
            return Err("surface form relief is invalid".into());
        }
        if !finite(&self.uv)
            || self.uv[0] <= 0.0
            || self.uv[1] <= 0.0
            || !(0.0..=1.0).contains(&self.uv[3])
        {
            return Err("surface form uv basis is invalid".into());
        }
        if self
            .order_palette
            .iter()
            .any(|entry| {
                !finite(entry)
                    || entry[..3].iter().any(|v| *v < 0.0 || *v > 4.0)
                    || entry[3] < 0.0
                    || entry[3] > 1.0
            })
            || self
                .order_field
                .iter()
                .any(|row| !finite(row) || row.iter().any(|v| *v < 0.1 || *v > 4.0))
            || !finite(&self.order_structure)
            || self.order_structure[0] < 0.0
            || self.order_structure[0] > 4.0
            || !(0.0..=1.0).contains(&self.order_structure[1])
            || self.order_structure[2] < 0.0
            || self.order_structure[2] > 0.5
            || self.order_structure[3] < 0.0
            || self.order_structure[3] > 0.8
            || !finite(&self.order_texture)
            || self.order_texture.iter().any(|v| !(0.0..=1.0).contains(v))
            || self
                .order_harmonics
                .iter()
                .flatten()
                .any(|v| !v.is_finite())
            || !(0.0..=1.0).contains(&self.order_harmonics[0][0])
            || !(0.0..=1.0).contains(&self.order_harmonics[0][1])
            || !(-1.0..=1.0).contains(&self.order_harmonics[0][2])
            || !(-1.0..=1.0).contains(&self.order_harmonics[0][3])
            || self.order_harmonics[1]
                .iter()
                .any(|v| !(0.0..=1.0).contains(v))
            || !finite(&self.order_grid_meta)
            || self
                .order_grid_meta
                .iter()
                .any(|v| !(0.0..=1.0).contains(v))
            || self.order_grid.iter().any(|word| {
                (0..4usize).any(|byte_index| {
                    let cell = ((*word >> (byte_index * 8)) & 0xff) as u8;
                    cell & 0x30 != 0
                        || (cell >> 6 == 0 && (cell & 0x0f) != 0)
                })
            })
        {
            return Err("surface form appearance order is invalid".into());
        }
        let origin = origin_from_form_code(self.seed[1])
            .ok_or_else(|| "surface form origin code is invalid".to_string())?;
        if self.seed[2] > u32::from(u8::MAX) {
            return Err("surface form producer code is invalid".into());
        }
        let producer = ProducerRelation::from_code(self.seed[2] as u8)
            .ok_or_else(|| "surface form producer code is invalid".to_string())?;
        ProvenanceRecord::new(origin, producer, self.seed[3]).validate()?;
        if self.appearance[0] != SURFACE_FACE_REFLECTANCE
            && self.appearance[0] != SURFACE_FACE_RADIANCE
        {
            return Err("surface form appearance face is invalid".into());
        }
        if self.appearance[1] != SURFACE_ATLAS_NONE
            && self.appearance[1] as usize >= FIELD_ATLAS_SLOTS
        {
            return Err("surface form field atlas tile is out of bounds".into());
        }
        if self.appearance[2]
            & !(SURFACE_APPEARANCE_SAMPLE_BEFORE_FORM | SURFACE_APPEARANCE_ATLAS_OWNER_MASK)
            != 0
        {
            return Err("surface form appearance flags are invalid".into());
        }
        if !origin.writes_evidence() {
            if self.appearance[0] == SURFACE_FACE_RADIANCE {
                return Err("inferred surface form cannot carry a radiance face".into());
            }
            if self.appearance[1] != SURFACE_ATLAS_NONE {
                return Err("inferred surface form cannot claim an observed page or field tile".into());
            }
        }
        if origin == Origin::Observed && !producer.allows_observed() {
            return Err("surface form provenance producer cannot claim observed".into());
        }
        Ok(())
    }

    pub fn writes_evidence(&self) -> bool {
        origin_from_form_code(self.seed[1]).is_some_and(|origin| origin.writes_evidence())
    }

    pub fn sample_before_form(&self) -> bool {
        self.appearance[2] & SURFACE_APPEARANCE_SAMPLE_BEFORE_FORM != 0
    }

    pub fn atlas_owner(&self) -> u16 {
        ((self.appearance[2] >> SURFACE_APPEARANCE_ATLAS_OWNER_SHIFT) & 0xFFFF) as u16
    }

    pub fn mip_bias_centi_levels(&self) -> u16 {
        (self.appearance[3] & 0xFFFF) as u16
    }

    pub fn mip_owner(&self) -> u16 {
        (self.appearance[3] >> SURFACE_APPEARANCE_MIP_OWNER_SHIFT) as u16
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SurfaceSpatialData {
    bands: [f32; 4],
    anisotropy: f32,
    edge_density: f32,
    contrast: f32,
    periodicity_scale: f32,
    component_size_mean: f32,
    relief: f32,
    spatial_roughness: f32,
    flow: f32,
    form_scale: f32,
    uv: [f32; 4],
}

pub(crate) fn normalized_bands(mut bands: [f32; 4]) -> [f32; 4] {
    let sum: f32 = bands.iter().sum::<f32>().max(1.0e-4);
    for value in &mut bands {
        *value /= sum;
    }
    bands
}

pub(crate) fn material_spatial_data(
    form_kind: u32,
    pattern: u32,
    depth: f32,
    scale: f32,
    anisotropy: f32,
    roughness: f32,
    transmission: f32,
) -> SurfaceSpatialData {
    let mut kind = form_kind;
    if kind == 0 {
        kind = match pattern {
            0 => 1,
            1 => 2,
            2 => 0,
            3 => 3,
            4 => 4,
            5 => 10,
            6 => 7,
            8 => 1,
            9 => 9,
            _ => 0,
        };
    }
    let (bands, base_aniso, edge, contrast, period, component, relief0, pitch0, uv, flow0) =
        match kind {
            1 => (
                [0.30, 0.42, 0.32, 0.18],
                0.75,
                0.14,
                0.34,
                1.0,
                0.35,
                0.30,
                0.26,
                [0.35, 1.0, 0.0, 1.0],
                0.0,
            ),
            2 => (
                [0.18, 0.32, 0.42, 0.22],
                0.35,
                0.08,
                0.30,
                1.0,
                0.20,
                0.25,
                0.12,
                [1.0, 1.0, 0.0, 1.0],
                0.0,
            ),
            3 => (
                [0.26, 0.34, 0.22, 0.10],
                0.60,
                0.42,
                0.34,
                1.0,
                0.52,
                0.55,
                0.52,
                [1.0, 0.5, 0.0, 1.0],
                0.0,
            ),
            4 => (
                [0.22, 0.28, 0.22, 0.12],
                0.15,
                0.36,
                0.26,
                1.0,
                0.60,
                0.30,
                1.00,
                [1.0, 1.0, 0.0, 1.0],
                0.0,
            ),
            5 => (
                [0.12, 0.32, 0.34, 0.18],
                0.85,
                0.22,
                0.32,
                1.0,
                0.25,
                0.45,
                0.18,
                [1.0, 1.0, 0.0, 1.0],
                0.0,
            ),
            6 => (
                [0.34, 0.26, 0.22, 0.16],
                0.05,
                0.12,
                0.28,
                0.0,
                0.70,
                0.30,
                0.40,
                [1.0, 1.0, 0.0, 1.0],
                0.0,
            ),
            7 | 34 => (
                [0.28, 0.34, 0.22, 0.10],
                0.50,
                0.40,
                0.32,
                1.0,
                0.52,
                0.50,
                0.48,
                [1.0, 0.5, 0.0, 1.0],
                0.0,
            ),
            9 => (
                [0.20, 0.30, 0.28, 0.16],
                0.30,
                0.42,
                0.30,
                1.0,
                0.62,
                0.45,
                0.62,
                [1.0, 1.0, 0.0, 1.0],
                0.0,
            ),
            10 => (
                [0.08, 0.14, 0.22, 0.20],
                0.10,
                0.02,
                0.24,
                0.0,
                0.35,
                0.35,
                0.30,
                [1.0, 1.0, 0.0, 1.0],
                1.0,
            ),
            _ => (
                [0.12, 0.10, 0.08, 0.05],
                0.0,
                0.06,
                0.12,
                0.0,
                0.45,
                0.05,
                0.50,
                [1.0, 1.0, 0.0, 1.0],
                0.0,
            ),
        };
    let form_scale = if scale.is_finite() && scale > 0.0 {
        match kind {
            1 | 2 => (1.0 / scale).clamp(0.02, 4.0),
            _ => scale.clamp(0.02, 8.0),
        }
    } else {
        pitch0
    };
    let aniso_scale = if anisotropy.is_finite() {
        (0.5 + 0.5 * anisotropy.clamp(0.0, 1.0)).clamp(0.25, 1.0)
    } else {
        1.0
    };
    let flow = if kind == 10 {
        clamp01(transmission).max(0.35) * flow0
    } else {
        flow0
    };
    let relief = if depth.is_finite() && depth > 0.0 {
        depth.clamp(0.0, 1.0)
    } else {
        relief0
    };
    SurfaceSpatialData {
        bands: normalized_bands(bands),
        anisotropy: (base_aniso * aniso_scale).clamp(-1.0, 1.0),
        edge_density: edge,
        contrast: contrast * (0.75 + 0.25 * clamp01(roughness)),
        periodicity_scale: period,
        component_size_mean: component,
        relief,
        spatial_roughness: clamp01(roughness),
        flow,
        form_scale,
        uv,
    }
}

pub(crate) fn clamp01(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub(crate) fn surface_seed_hash(slot: usize, tag: u32, values: &[u32]) -> u32 {
    let mut hash = 0x811c_9dc5u32;
    let mut feed = |word: u32| {
        for byte in word.to_le_bytes() {
            hash ^= u32::from(byte);
            hash = hash.wrapping_mul(0x0100_0193);
        }
    };
    feed(slot as u32);
    feed(tag);
    for &value in values {
        feed(value);
    }
    hash
}

/// Compile one resident synthetic material slot into the one surface form
/// descriptor. The material pattern/form is an input datum, never a shader
/// branch; spatial bands, relief, roughness and scale are all stored as data.
pub fn compile_material_surface_form(
    slot: usize,
    material: &crate::level::SyntheticMaterial,
) -> Result<SurfaceFormGpu, String> {
    use rheo_dzog::provenance::{Origin, ProducerRelation};
    if slot >= SYNTH_SURFACE_FORM_SLOTS {
        return Err("surface form material slot is out of bounds".into());
    }
    let scalars = [
        material.roughness,
        material.metallic,
        material.transmission,
        material.ior,
        material.density,
        material.bullseye,
        material.dispersion,
    ];
    let all_finite = material
        .base
        .iter()
        .chain(material.accent.iter())
        .chain(material.absorption.iter())
        .chain(material.back_albedo.iter())
        .chain(material.form.iter())
        .chain(scalars.iter())
        .all(|value| value.is_finite());
    if !all_finite {
        return Err("material surface form input is not finite".into());
    }
    let form_kind = material.form[0].round().max(0.0) as u32;
    let spatial = material_spatial_data(
        form_kind,
        material.kind,
        material.form[1],
        material.form[2],
        material.form[3],
        material.roughness,
        material.transmission,
    );
    let seed = surface_seed_hash(
        slot,
        form_kind,
        &[
            material.kind,
            material.form[1].to_bits(),
            material.form[2].to_bits(),
            material.form[3].to_bits(),
            material.base[0].to_bits(),
            material.base[1].to_bits(),
            material.base[2].to_bits(),
            material.roughness.to_bits(),
            material.metallic.to_bits(),
        ],
    );
    let form = SurfaceFormGpu {
        albedo: [
            clamp01(material.base[0]),
            clamp01(material.base[1]),
            clamp01(material.base[2]),
            clamp01(if material.roughness > 0.0 { material.roughness } else { 0.55 }),
        ],
        optics: [
            clamp01(material.metallic),
            0.0,
            spatial.form_scale,
            1.0,
        ],
        bands: spatial.bands,
        stats: [
            spatial.anisotropy,
            spatial.edge_density,
            spatial.contrast,
            spatial.periodicity_scale,
        ],
        relief: [
            spatial.component_size_mean,
            spatial.relief,
            spatial.spatial_roughness,
            spatial.flow,
        ],
        seed: [seed, origin_form_code(Origin::Inferred), u32::from(ProducerRelation::InferredClosure.code()), 0],
        appearance: [SURFACE_FACE_REFLECTANCE, SURFACE_ATLAS_NONE, SURFACE_APPEARANCE_SAMPLE_BEFORE_FORM, 0],
        uv: spatial.uv,
        order_palette: [[1.0, 1.0, 1.0, 0.0]; 4],
        order_field: [[1.0; 4]; 4],
        order_style: [1.0, 1.0, 0.72, 1.0],
        order_style2: [0.14, 1.0, 0.0, 0.0],
        order_structure: [0.0; 4],
        order_texture: [0.0; 4],
        order_grid: [0; 16],
        order_harmonics: [[0.0; 4]; 2],
        order_grid_meta: [0.0; 4],
    };
    form.validate()?;
    Ok(form)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArchitectureSurfaceInput {
    pub role: u32,
    pub material_form: u32,
    pub form_scale: f32,
    pub roughness: f32,
    pub metallic: f32,
    pub albedo: [f32; 3],
    pub emission: f32,
    pub origin: rheo_dzog::provenance::Origin,
    pub generation: u32,
    /// Seed-measured closure record `[lamp_white_mix, lamp_radiance, trim_level, trim_neutral_mix]`.
    pub closure: [f32; 4],
    /// Per-material field atlas tile granted only to observed provenance.
    pub field_atlas: Option<u32>,
    /// Measured support spatial form propagated from the observed material
    /// p-set; `None` keeps the named descriptor prior.
    pub spatial: Option<rheo_dzog::observed_world::SpatialFormStats>,
    /// Measured appearance order (palette + field) propagated from the
    /// observed material p-set; synthesized on inferred carriers, never a page.
    pub order: Option<rheo_dzog::observed_world::AppearanceOrder>,
}

/// One exact-architecture/object carrier triangle paired with a direct CPU
/// `rheo_dzog::SurfaceForm` row. `form_row` indexes the `forms` slice passed
/// to [`RoomRenderer::set_architecture_triangles_with_surface_forms`];
/// `field_tile` is the optional observed field atlas tile; `provenance` is the
/// carrier's own record and is joined with the form provenance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceFormCarrierTriangle {
    pub triangle: ObservedTriangle,
    pub form_row: u32,
    pub provenance: rheo_dzog::provenance::ProvenanceRecord,
    pub field_tile: Option<u32>,
}

/// One validated carrier triangle ready for the architecture bank, paired
/// with its unified protocol record so upload and query share one join law.
#[derive(Debug)]
pub(crate) struct PreparedSurfaceCarrier {
    pub(crate) triangle: ObservedTriangle,
    pub(crate) gpu: SurfaceFormGpu,
    /// Protocol record that certified eligibility/join/digest for this carrier.
    #[allow(dead_code)]
    pub(crate) record: crate::surface_query::SurfaceCarrierRecord,
}

/// Deterministic hit point/normal for one carrier triangle. The normal is the
/// authored face normal when finite/non-zero, else the geometric winding
/// normal; the point is the triangle centroid.
pub(crate) fn triangle_carrier_frame(triangle: &ObservedTriangle) -> ([f32; 3], [f32; 3]) {
    let point = [
        (triangle.p0[0] + triangle.p1[0] + triangle.p2[0]) / 3.0,
        (triangle.p0[1] + triangle.p1[1] + triangle.p2[1]) / 3.0,
        (triangle.p0[2] + triangle.p1[2] + triangle.p2[2]) / 3.0,
    ];
    let mut normal = [triangle.normal[0], triangle.normal[1], triangle.normal[2]];
    let mut len2 = normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2];
    if !len2.is_finite() || len2 <= 1.0e-16 {
        let e1 = [
            triangle.p1[0] - triangle.p0[0],
            triangle.p1[1] - triangle.p0[1],
            triangle.p1[2] - triangle.p0[2],
        ];
        let e2 = [
            triangle.p2[0] - triangle.p0[0],
            triangle.p2[1] - triangle.p0[1],
            triangle.p2[2] - triangle.p0[2],
        ];
        normal = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        len2 = normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2];
    }
    if len2.is_finite() && len2 > 1.0e-16 {
        let inv = 1.0 / len2.sqrt();
        normal = [normal[0] * inv, normal[1] * inv, normal[2] * inv];
    } else {
        normal = [0.0, 0.0, 1.0];
    }
    (point, normal)
}

/// Architecture carrier role preserved before normal.w stores a form row.
pub(crate) fn architecture_triangle_role(triangle: &ObservedTriangle) -> u32 {
    if triangle.normal[3] <= -4100.0 {
        (-triangle.normal[3] - 4100.0).round().max(0.0) as u32
    } else {
        0
    }
}

/// Point validated carrier triangles at their compiled form rows while
/// retaining the original role-encoded triangles for emitter classification.
pub(crate) fn encode_architecture_carrier_triangles(
    table: &mut SurfaceFormTable,
    prepared: Vec<PreparedSurfaceCarrier>,
) -> Result<(Vec<ObservedTriangle>, Vec<ObservedTriangle>), String> {
    let mut light_triangles = Vec::with_capacity(prepared.len());
    let mut gpu_triangles = Vec::with_capacity(prepared.len());
    for carrier in prepared {
        light_triangles.push(carrier.triangle);
        let gpu = carrier.gpu;
        let row = table
            .intern_arch_compiled(gpu)
            .unwrap_or(SURFACE_FORM_ARCH_BASE as u32);
        let mut triangle = carrier.triangle;
        triangle.normal[3] = -(4100.0 + row as f32);
        // The compiled form albedo is the carrier colour; emission stays in
        // the carrier's own albedo.w record.
        triangle.albedo[0] = gpu.albedo[0];
        triangle.albedo[1] = gpu.albedo[1];
        triangle.albedo[2] = gpu.albedo[2];
        gpu_triangles.push(triangle);
    }
    Ok((light_triangles, gpu_triangles))
}

/// Validate and compile direct CPU `SurfaceForm` rows plus per-carrier
/// triangle provenance/field tile without touching GPU state. All carriers and
/// rows are checked before any mutation (atomic refusal) through the unified
/// `SurfaceQuery` carrier record law: carrier eligibility, provenance join
/// (inferred-on-observed refused), support digest, confidence and geometry.
/// Returns the prepared carriers and the number of unique compiled rows.
pub(crate) fn prepare_surface_form_carriers(
    forms: &[rheo_dzog::surface_form::SurfaceForm],
    carriers: &[SurfaceFormCarrierTriangle],
) -> Result<(Vec<PreparedSurfaceCarrier>, usize), String> {
    let compiled: Vec<SurfaceFormGpu> = forms
        .iter()
        .enumerate()
        .map(|(index, form)| {
            compile_surface_form(form)
                .map_err(|error| format!("architecture surface form row {index}: {error}"))
        })
        .collect::<Result<_, _>>()?;
    let capacity = SURFACE_FORM_SLOTS - SURFACE_FORM_ARCH_BASE - 1;
    let mut prepared = Vec::with_capacity(carriers.len());
    let mut unique: Vec<SurfaceFormGpu> = Vec::new();
    for (index, carrier) in carriers.iter().enumerate() {
        carrier
            .provenance
            .validate()
            .map_err(|error| format!("surface carrier {index}: {error}"))?;
        let form = forms.get(carrier.form_row as usize).ok_or_else(|| {
            format!(
                "surface carrier {index}: form row {} out of bounds",
                carrier.form_row
            )
        })?;
        let (point, normal) = triangle_carrier_frame(&carrier.triangle);
        // The direct carrier triangle has no separate material handle; the
        // SurfaceForm's form id is its material/form record identity.
        let record = crate::surface_query::SurfaceCarrierRecord::new(
            crate::surface_query::SurfaceCarrier::ExactArchitectureObject,
            index as u64,
            form.form,
            *form,
            carrier.provenance,
            form.confidence,
            point,
            normal,
            0.0,
        )
        .map_err(|error| format!("surface carrier {index}: {error}"))?;
        let joined = record
            .joined_provenance()
            .map_err(|error| format!("surface carrier {index}: {error}"))?;
        let mut gpu = compiled[carrier.form_row as usize];
        let writes_evidence = joined.origin.writes_evidence();
        let record = if let Some(tile) = carrier.field_tile {
            if tile as usize >= FIELD_ATLAS_SLOTS {
                return Err(format!(
                    "surface carrier {index}: field atlas tile {tile} out of bounds"
                ));
            }
            if !writes_evidence || !form.provenance.origin.writes_evidence() {
                return Err(format!(
                    "surface carrier {index}: inferred carrier cannot claim an observed field tile"
                ));
            }
            gpu.appearance[1] = tile;
            record
                .with_field_tile(tile)
                .map_err(|error| format!("surface carrier {index}: {error}"))?
        } else {
            if !writes_evidence {
                // Inferred carriers own no observed radiance face or page.
                gpu.appearance[0] = SURFACE_FACE_REFLECTANCE;
                gpu.appearance[1] = SURFACE_ATLAS_NONE;
            }
            record
        };
        gpu.validate()
            .map_err(|error| format!("surface carrier {index}: {error}"))?;
        if !unique.iter().any(|existing| *existing == gpu) {
            unique.push(gpu);
        }
        let mut triangle = carrier.triangle;
        triangle.p2[3] = encode_architecture_provenance(joined.origin);
        prepared.push(PreparedSurfaceCarrier {
            triangle,
            gpu,
            record,
        });
    }
    if unique.len() > capacity {
        return Err(format!(
            "architecture surface form table has {} unique rows, capacity {}",
            unique.len(),
            capacity
        ));
    }
    Ok((prepared, unique.len()))
}

/// Pure legacy carrier preparation: derive one CPU `SurfaceForm` row per
/// exact-architecture triangle and route it through the same
/// `prepare_surface_form_carriers` protocol join law as the direct path.
/// Returns an error (atomic refusal) instead of bypassing the join law.
pub(crate) fn prepare_legacy_architecture_carriers(
    triangles: &[ObservedTriangle],
    field_tiles: &[u32],
    closure: [f32; 4],
    field_enabled: bool,
) -> Result<(Vec<PreparedSurfaceCarrier>, usize), String> {
    let mut forms = Vec::with_capacity(triangles.len());
    let mut carriers = Vec::with_capacity(triangles.len());
    for (tri_index, tri) in triangles.iter().enumerate() {
        let role = if tri.normal[3] <= -4100.0 {
            (-tri.normal[3] - 4100.0).round().max(0.0) as u32
        } else {
            0
        };
        let origin = decode_architecture_provenance(tri.p2[3])
            .unwrap_or(rheo_dzog::provenance::Origin::Inferred);
        let material_form = if tri.uv0[1].is_finite() {
            tri.uv0[1].round().max(0.0) as u32
        } else {
            0
        };
        let field_tile = match field_tiles.get(tri_index).copied() {
            Some(tile) if tile != SURFACE_ATLAS_NONE => Some(tile),
            Some(_) => None,
            // Legacy callers without a per-triangle map retain the old
            // reserved swatch 0 on observed carriers only.
            None => Some(0),
        };
        let input = ArchitectureSurfaceInput {
            role,
            material_form,
            form_scale: tri.uv0[0],
            roughness: tri.uv0[2],
            metallic: tri.uv0[3],
            albedo: [tri.albedo[0], tri.albedo[1], tri.albedo[2]],
            emission: tri.albedo[3],
            origin,
            generation: 0,
            closure,
            field_atlas: if field_enabled
                && origin.writes_evidence()
                && tri.normal[3] <= -4100.0
            {
                field_tile
            } else {
                None
            },
            spatial: None,
            order: None,
        };
        let form = architecture_surface_form(&input)
            .map_err(|error| format!("legacy architecture carrier {tri_index}: {error}"))?;
        forms.push(form);
        carriers.push(SurfaceFormCarrierTriangle {
            triangle: *tri,
            form_row: tri_index as u32,
            provenance: form.provenance,
            field_tile: if field_enabled
                && origin.writes_evidence()
                && tri.normal[3] <= -4100.0
            {
                field_tile
            } else {
                None
            },
        });
    }
    prepare_surface_form_carriers(&forms, &carriers)
}

/// CPU carrier-selection adapter for the unified `surface_query` protocol.
/// Carrier precedence and provenance joins are the same law the shader carrier
/// ladder projects.
pub fn select_room_surface_carrier(
    candidates: &[crate::surface_query::SurfaceHit],
    ray: crate::surface_query::SurfaceRay,
) -> Result<Option<crate::surface_query::SurfaceHit>, String> {
    crate::surface_query::select_surface_hit(candidates, ray)
}

/// Unified room carrier dispatch. Visibility, shadow, GI and walk-facing
/// selection all call the same `SurfaceQuery` precedence/provenance/parity law
/// over registered observed-witness/mesh, exact architecture/object, Holon DDA
/// and implicit-shell carrier records. No purpose or carrier-role branch.
#[derive(Clone, Debug, Default)]
pub struct RoomSurfaceDispatch {
    registry: crate::surface_query::SurfaceQueryRegistry,
}

impl RoomSurfaceDispatch {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, record: SurfaceCarrierRecord) -> Result<(), String> {
        self.registry.register(record)
    }

    /// Register a batch atomically: every record is validated through the
    /// `SurfaceCarrierRecord` law before the dispatch mutates, so a rejected
    /// record cannot leave a partial carrier set.
    pub fn register_atomic(&mut self, records: &[SurfaceCarrierRecord]) -> Result<(), String> {
        let mut next = self.registry.clone();
        for (index, record) in records.iter().enumerate() {
            next.register(record.clone())
                .map_err(|error| format!("surface carrier batch {index}: {error}"))?;
        }
        self.registry = next;
        Ok(())
    }

    /// Register every renderer carrier kind in one deterministic pass. This is
    /// the explicit entry point for observed witness/mesh, exact architecture/
    /// object, Holon field and implicit shell/panel records.
    pub fn register_renderer_carriers(
        &mut self,
        records: &[SurfaceCarrierRecord],
    ) -> Result<(), String> {
        self.register_atomic(records)
    }

    /// Replace the complete renderer carrier set atomically. Used when play
    /// uploads a fresh scene: every record is validated before the previous
    /// carrier set is swapped out.
    pub fn replace_atomic(&mut self, records: &[SurfaceCarrierRecord]) -> Result<(), String> {
        self.registry.replace(records)
    }

    pub fn replace_renderer_carriers(
        &mut self,
        records: &[SurfaceCarrierRecord],
    ) -> Result<(), String> {
        self.replace_atomic(records)
    }

    pub fn clear(&mut self) {
        self.registry.clear();
    }

    #[allow(clippy::too_many_arguments)]
    fn register_kind(
        &mut self,
        carrier: SurfaceCarrier,
        primitive: u64,
        material: u32,
        form: rheo_dzog::surface_form::SurfaceForm,
        carrier_provenance: rheo_dzog::provenance::ProvenanceRecord,
        confidence: f32,
        point: [f32; 3],
        normal: [f32; 3],
        t: f32,
    ) -> Result<(), String> {
        let record = SurfaceCarrierRecord::new(
            carrier,
            primitive,
            material,
            form,
            carrier_provenance,
            confidence,
            point,
            normal,
            t,
        )?;
        self.register(record)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn register_observed_witness_depth(
        &mut self,
        primitive: u64,
        material: u32,
        form: rheo_dzog::surface_form::SurfaceForm,
        provenance: rheo_dzog::provenance::ProvenanceRecord,
        confidence: f32,
        point: [f32; 3],
        normal: [f32; 3],
        t: f32,
    ) -> Result<(), String> {
        self.register_kind(
            SurfaceCarrier::ObservedWitnessDepth,
            primitive,
            material,
            form,
            provenance,
            confidence,
            point,
            normal,
            t,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn register_observed_mesh_leaf(
        &mut self,
        primitive: u64,
        material: u32,
        form: rheo_dzog::surface_form::SurfaceForm,
        provenance: rheo_dzog::provenance::ProvenanceRecord,
        confidence: f32,
        point: [f32; 3],
        normal: [f32; 3],
        t: f32,
    ) -> Result<(), String> {
        self.register_kind(
            SurfaceCarrier::ObservedMeshLeaf,
            primitive,
            material,
            form,
            provenance,
            confidence,
            point,
            normal,
            t,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn register_exact_architecture_object(
        &mut self,
        primitive: u64,
        material: u32,
        form: rheo_dzog::surface_form::SurfaceForm,
        provenance: rheo_dzog::provenance::ProvenanceRecord,
        confidence: f32,
        point: [f32; 3],
        normal: [f32; 3],
        t: f32,
    ) -> Result<(), String> {
        self.register_kind(
            SurfaceCarrier::ExactArchitectureObject,
            primitive,
            material,
            form,
            provenance,
            confidence,
            point,
            normal,
            t,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn register_holon_field_dda(
        &mut self,
        primitive: u64,
        material: u32,
        form: rheo_dzog::surface_form::SurfaceForm,
        provenance: rheo_dzog::provenance::ProvenanceRecord,
        confidence: f32,
        point: [f32; 3],
        normal: [f32; 3],
        t: f32,
    ) -> Result<(), String> {
        self.register_kind(
            SurfaceCarrier::HolonFieldDda,
            primitive,
            material,
            form,
            provenance,
            confidence,
            point,
            normal,
            t,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn register_implicit_shell_panel(
        &mut self,
        primitive: u64,
        material: u32,
        form: rheo_dzog::surface_form::SurfaceForm,
        provenance: rheo_dzog::provenance::ProvenanceRecord,
        confidence: f32,
        point: [f32; 3],
        normal: [f32; 3],
        t: f32,
    ) -> Result<(), String> {
        self.register_kind(
            SurfaceCarrier::ImplicitShell,
            primitive,
            material,
            form,
            provenance,
            confidence,
            point,
            normal,
            t,
        )
    }

    pub fn entries(&self) -> &[SurfaceCarrierRecord] {
        self.registry.entries()
    }

    /// Project the registered carrier set onto the bounded GPU carrier table.
    pub fn gpu_table(&self) -> Result<SurfaceCarrierGpuTable, String> {
        self.registry.gpu_table()
    }

    pub fn select(
        &self,
        ray: crate::surface_query::SurfaceRay,
    ) -> Result<Option<crate::surface_query::SurfaceHit>, String> {
        self.registry.select(ray)
    }

    pub fn select_visibility(
        &self,
        ray: crate::surface_query::SurfaceRay,
    ) -> Result<Option<crate::surface_query::SurfaceHit>, String> {
        self.select(ray)
    }

    pub fn select_shadow(
        &self,
        ray: crate::surface_query::SurfaceRay,
    ) -> Result<Option<crate::surface_query::SurfaceHit>, String> {
        self.select(ray)
    }

    pub fn select_gi(
        &self,
        ray: crate::surface_query::SurfaceRay,
    ) -> Result<Option<crate::surface_query::SurfaceHit>, String> {
        self.select(ray)
    }

    pub fn select_walk(
        &self,
        ray: crate::surface_query::SurfaceRay,
    ) -> Result<Option<crate::surface_query::SurfaceHit>, String> {
        self.select(ray)
    }
}

impl crate::surface_query::SurfaceQuery for RoomSurfaceDispatch {
    fn query(&self, ray: crate::surface_query::SurfaceRay) -> Option<crate::surface_query::SurfaceHit> {
        self.select(ray).ok().flatten()
    }
}

/// Bootstrap the bounded GPU carrier table with one enabled validated row for
/// every renderer carrier kind. The rows keep the proven-to-render behavior:
/// observed witness/mesh rows write evidence; Holon and implicit shell rows
/// are inferred and never claim observed pages. Path uploads replace individual
/// rows with the registered carrier metadata.
pub(crate) fn default_renderer_carrier_table() -> SurfaceCarrierGpuTable {
    use rheo_dzog::provenance::{Origin, ProducerRelation, ProvenanceRecord};
    let mut table = SurfaceCarrierGpuTable::new();
    for carrier in SurfaceCarrier::ALL {
        let provenance = if carrier.is_observed_carrier() {
            ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObservedEvidence, 1)
        } else if carrier == SurfaceCarrier::ExactArchitectureObject {
            // Exact architecture/object provenance is per hit (the registered
            // triangle encodes the joined origin); the class row stays an
            // observed-capable carrier with an inferred fallback form.
            ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObservedEvidence, 1)
        } else {
            ProvenanceRecord::inferred_closure(0)
        };
        let form = carrier_form_placeholder(provenance, u32::from(carrier.rank()) + 1)
            .expect("bootstrap carrier form is valid");
        let row = SurfaceCarrierGpu::from_class(
            carrier,
            u64::from(carrier.rank()),
            0,
            form,
            provenance,
            1.0,
            0,
            true,
        )
        .expect("bootstrap carrier row is valid");
        table.set_row(row).expect("bootstrap carrier row validates");
    }
    table
}

/// Deterministically fold registered records of one carrier kind into its GPU
/// table row, preserving the row's current enabled flag (explicit disable is
/// never overwritten by a later upload).
pub(crate) fn carrier_row_from_records(
    carrier: SurfaceCarrier,
    records: &[SurfaceCarrierRecord],
    enabled: bool,
) -> Result<Option<SurfaceCarrierGpu>, String> {
    if records.is_empty() {
        return Ok(None);
    }
    let table = SurfaceCarrierGpuTable::from_records(records)?;
    let mut row = *table.row(carrier);
    row.identity[1] = u32::from(enabled);
    row.validate()?;
    Ok(Some(row))
}

/// Validate and upload a complete carrier registry table into the renderer's
/// GPU table buffer (binding 66). The payload is padded to the fixed table
/// byte size; an invalid table is refused before any write.
pub fn upload_surface_carrier_table(
    queue: &wgpu::Queue,
    buffer: &wgpu::Buffer,
    table: &SurfaceCarrierGpuTable,
) -> Result<(), String> {
    let bytes = table.upload_bytes()?;
    queue.write_buffer(buffer, 0, &bytes);
    Ok(())
}

/// Validate and upload a complete dynamic process metadata table into its GPU
/// buffer (binding 67). An invalid table is refused before any write.
pub fn upload_process_metadata_table(
    queue: &wgpu::Queue,
    buffer: &wgpu::Buffer,
    table: &ProcessMetadataGpuTable,
) -> Result<(), String> {
    let bytes = table.upload_bytes()?;
    queue.write_buffer(buffer, 0, &bytes);
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct DescriptorProfileKey {
    level: u32,
    gain: u32,
    mix: u32,
    neutral: u32,
    spatial_form: u32,
    lamp_closure: u32,
}

pub(crate) fn descriptor_profile_key(profile: &DescriptorProfile) -> DescriptorProfileKey {
    DescriptorProfileKey {
        level: match profile.level {
            LevelRule::Fixed(value) => value.to_bits(),
            LevelRule::Trim => u32::MAX,
        },
        gain: profile.gain.to_bits(),
        mix: match profile.mix {
            MixRule::Zero => 0,
            MixRule::TrimMix => 1,
            MixRule::Closure0 => 2,
        },
        neutral: match profile.neutral {
            NeutralTone::Trim => 0,
            NeutralTone::White => 1,
        },
        spatial_form: profile.spatial_form,
        lamp_closure: u32::from(profile.lamp_closure),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ArchitectureFormKey {
    descriptor: DescriptorProfileKey,
    material_form: u32,
    form_scale: u32,
    roughness: u32,
    metallic: u32,
    albedo: [u32; 3],
    emission: u32,
    origin: u32,
    generation: u32,
    closure: [u32; 4],
    field_atlas: u32,
    spatial: Option<[u32; 11]>,
    order: Option<OrderFormKey>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct OrderFormKey {
    floats: [u32; 52],
    grid: [u32; 16],
}

fn order_form_key(order: Option<rheo_dzog::observed_world::AppearanceOrder>) -> Option<OrderFormKey> {
    let order = order?;
    if order.is_identity() {
        return None;
    }
    let mut floats = [0u32; 52];
    let mut cursor = 0usize;
    let mut push = |value: f32| {
        floats[cursor] = value.to_bits();
        cursor += 1;
    };
    for colour in order.palette {
        for channel in colour {
            push(channel);
        }
    }
    for value in order.weights {
        push(value);
    }
    for row in order.field {
        for value in row {
            push(value);
        }
    }
    for value in order.structure {
        push(value);
    }
    for value in order.texture {
        push(value);
    }
    for value in order.harmonics {
        push(value);
    }
    for value in order.grid_meta {
        push(value);
    }
    debug_assert_eq!(cursor, floats.len());
    let mut grid = [0u32; 16];
    for (index, cell) in order.grid.iter().flatten().enumerate() {
        grid[index / 4] |= u32::from(*cell) << ((index % 4) * 8);
    }
    Some(OrderFormKey { floats, grid })
}

pub(crate) fn spatial_form_bits(spatial: Option<rheo_dzog::observed_world::SpatialFormStats>) -> Option<[u32; 11]> {
    spatial.map(|s| [
        s.band_energy[0].to_bits(),
        s.band_energy[1].to_bits(),
        s.band_energy[2].to_bits(),
        s.band_energy[3].to_bits(),
        s.orientation_anisotropy.to_bits(),
        s.edge_density.to_bits(),
        s.contrast.to_bits(),
        s.periodicity_scale.to_bits(),
        s.component_size_mean.to_bits(),
        s.relief.to_bits(),
        s.roughness.to_bits(),
    ])
}

pub(crate) fn architecture_form_key(input: &ArchitectureSurfaceInput) -> ArchitectureFormKey {
    let descriptor = descriptor_profile(input.material_form, input.role);
    ArchitectureFormKey {
        descriptor: descriptor_profile_key(&descriptor),
        material_form: input.material_form,
        form_scale: input.form_scale.to_bits(),
        roughness: input.roughness.to_bits(),
        metallic: input.metallic.to_bits(),
        albedo: [
            input.albedo[0].to_bits(),
            input.albedo[1].to_bits(),
            input.albedo[2].to_bits(),
        ],
        emission: input.emission.to_bits(),
        origin: origin_form_code(input.origin),
        generation: input.generation,
        closure: [
            input.closure[0].to_bits(),
            input.closure[1].to_bits(),
            input.closure[2].to_bits(),
            input.closure[3].to_bits(),
        ],
        field_atlas: input.field_atlas.unwrap_or(SURFACE_ATLAS_NONE),
        spatial: spatial_form_bits(input.spatial),
        order: order_form_key(input.order),
    }
}

/// Preserve the seed material's chromaticity while setting the reflectance
/// luminance for one carrier. Runs once on the host; the shader sees only the
/// resulting albedo data.
/// Neutral reflectance luma the observed world normalizes material p-sets to.
pub(crate) const NEUTRAL_REFLECTANCE_LUMA: f32 = 0.42;

pub(crate) fn architecture_albedo(seed_rgb: [f32; 3], level: f32, gain: f32) -> [f32; 3] {
    let seed_luma = (0.2126 * seed_rgb[0] + 0.7152 * seed_rgb[1] + 0.0722 * seed_rgb[2]).max(0.04);
    // Preserve measured material luminance relative to the neutral reflectance
    // reference (0.42) instead of flattening every seed to the role level:
    // observed-world brightness p-sets and region light priors survive the
    // descriptor compile while the role level/gain prior still shapes form.
    let relative_luma = (seed_luma / NEUTRAL_REFLECTANCE_LUMA).clamp(0.25, 2.75);
    let mut out = [0.0f32; 3];
    for axis in 0..3 {
        let ratio = (seed_rgb[axis] / seed_luma.max(0.04)).clamp(0.18, 4.00);
        let tint = ratio;
        out[axis] = (tint * level * gain * relative_luma).clamp(0.012, 0.90);
    }
    out
}

#[derive(Clone, Copy)]
pub(crate) struct SpatialFormProfile {
    bands: [f32; 4],
    anisotropy: f32,
    edge_density: f32,
    contrast: f32,
    periodicity_scale: f32,
    component_size_mean: f32,
    relief: f32,
    uv: [f32; 4],
    /// Form scale used when no measured scale is supplied; `0.5` is neutral.
    fallback_scale: f32,
}

pub(crate) const DEFAULT_SPATIAL_PROFILE: SpatialFormProfile = SpatialFormProfile {
    bands: [0.25, 0.25, 0.25, 0.25],
    anisotropy: 0.0,
    edge_density: 0.05,
    contrast: 0.10,
    periodicity_scale: 0.0,
    component_size_mean: 0.45,
    relief: 0.10,
    uv: [1.0, 1.0, 0.0, 1.0],
    fallback_scale: 0.5,
};

/// Form-profile table: descriptor/material form id -> spatial data. This is
/// host compilation data, not a shader role branch; the shader receives only
/// the compiled `SurfaceForm` row.
pub(crate) const SPATIAL_FORM_PROFILES: &[(u32, SpatialFormProfile)] = &[
    (
        1,
        SpatialFormProfile {
            bands: [0.38, 0.42, 0.30, 0.18],
            anisotropy: 0.78,
            edge_density: 0.16,
            contrast: 0.32,
            periodicity_scale: 1.0,
            component_size_mean: 0.26,
            relief: 0.50,
            uv: [0.35, 1.0, 0.0, 1.0],
            fallback_scale: 0.26,
        },
    ),
    (
        2,
        SpatialFormProfile {
            bands: [0.16, 0.28, 0.36, 0.20],
            anisotropy: 0.40,
            edge_density: 0.10,
            contrast: 0.28,
            periodicity_scale: 1.0,
            component_size_mean: 0.45,
            relief: 0.35,
            uv: [1.0, 1.0, 0.0, 1.0],
            fallback_scale: 0.5,
        },
    ),
    (
        3,
        SpatialFormProfile {
            bands: [0.10, 0.20, 0.34, 0.36],
            anisotropy: 0.90,
            edge_density: 0.42,
            contrast: 0.38,
            periodicity_scale: 1.0,
            component_size_mean: 0.30,
            relief: 0.55,
            uv: [1.0, 1.0, 0.0, 1.0],
            fallback_scale: 0.30,
        },
    ),
    (
        4,
        SpatialFormProfile {
            bands: [0.20, 0.28, 0.22, 0.12],
            anisotropy: 0.10,
            edge_density: 0.32,
            contrast: 0.28,
            periodicity_scale: 1.0,
            component_size_mean: 0.60,
            relief: 0.32,
            uv: [1.0, 1.0, 0.0, 1.0],
            fallback_scale: 1.28,
        },
    ),
    (
        5,
        SpatialFormProfile {
            bands: [0.10, 0.28, 0.34, 0.20],
            anisotropy: 0.80,
            edge_density: 0.35,
            contrast: 0.30,
            periodicity_scale: 1.0,
            component_size_mean: 0.18,
            relief: 0.40,
            uv: [1.0, 1.0, 0.0, 1.0],
            fallback_scale: 0.16,
        },
    ),
    (
        6,
        SpatialFormProfile {
            bands: [0.18, 0.22, 0.22, 0.14],
            anisotropy: 0.20,
            edge_density: 0.28,
            contrast: 0.22,
            periodicity_scale: 1.0,
            component_size_mean: 0.45,
            relief: 0.25,
            uv: [1.0, 1.0, 0.0, 1.0],
            fallback_scale: 0.65,
        },
    ),
    (
        7,
        SpatialFormProfile {
            bands: [0.24, 0.32, 0.24, 0.12],
            anisotropy: 0.50,
            edge_density: 0.36,
            contrast: 0.30,
            periodicity_scale: 1.0,
            component_size_mean: 0.45,
            relief: 0.45,
            uv: [1.0, 0.5, 0.0, 1.0],
            fallback_scale: 0.48,
        },
    ),
    (
        9,
        SpatialFormProfile {
            bands: [0.08, 0.16, 0.36, 0.40],
            anisotropy: 0.30,
            edge_density: 0.42,
            contrast: 0.30,
            periodicity_scale: 1.0,
            component_size_mean: 0.45,
            relief: 0.45,
            uv: [1.0, 1.0, 0.0, 1.0],
            fallback_scale: 0.62,
        },
    ),
    (
        11,
        SpatialFormProfile {
            // Door frame/inset/bevel relief: vertical leaf anisotropy with
            // fine bevel edges and a deeper inset than panel or masonry.
            bands: [0.08, 0.14, 0.28, 0.40],
            anisotropy: 0.68,
            edge_density: 0.56,
            contrast: 0.42,
            periodicity_scale: 1.0,
            component_size_mean: 0.30,
            relief: 0.72,
            uv: [0.55, 1.0, 0.0, 1.0],
            fallback_scale: 0.68,
        },
    ),
];

pub(crate) fn spatial_form_profile(form: u32) -> SpatialFormProfile {
    SPATIAL_FORM_PROFILES
        .iter()
        .find(|(id, _)| *id == form)
        .map_or(DEFAULT_SPATIAL_PROFILE, |(_, profile)| *profile)
}

#[derive(Clone, Copy)]
pub(crate) enum NeutralTone {
    Trim,
    White,
}

#[derive(Clone, Copy)]
pub(crate) enum LevelRule {
    Fixed(f32),
    Trim,
}

#[derive(Clone, Copy)]
pub(crate) enum MixRule {
    Zero,
    TrimMix,
    Closure0,
}

#[derive(Clone, Copy)]
pub(crate) struct DescriptorProfile {
    material_form: u32,
    level: LevelRule,
    gain: f32,
    mix: MixRule,
    neutral: NeutralTone,
    spatial_form: u32,
    /// Role-only luminaire fallback: emission floors at the closure lamp flux.
    lamp_closure: bool,
}

use rheo_dzog::observed_level::{MATERIAL_FORM_DOOR, MATERIAL_FORM_PANEL};
use rheo_dzog::unfoldment::{
    ARCH_FORM_ACCENT, ARCH_FORM_CEILING, ARCH_FORM_CROWN_TRIM, ARCH_FORM_DARK_REVEAL,
    ARCH_FORM_DECAL, ARCH_FORM_DOOR, ARCH_FORM_FLOOR, ARCH_FORM_LAMP, ARCH_FORM_MACHINE,
    ARCH_FORM_RIB, ARCH_FORM_SCREEN, ARCH_FORM_VENT, ARCH_FORM_WALL_MASONRY,
    ARCH_FORM_WALL_PANEL, ARCH_FORM_WALL_TIMBER,
};

/// Descriptor -> compiled surface profile table. Observed/measured form ids
/// use the same table; the host compiles data once, and no shader branch
/// selects a descriptor.
pub(crate) const DESCRIPTOR_PROFILES: &[DescriptorProfile] = &[
    DescriptorProfile { material_form: ARCH_FORM_WALL_MASONRY, level: LevelRule::Fixed(0.36), gain: 0.62, mix: MixRule::Zero, neutral: NeutralTone::Trim, spatial_form: 3, lamp_closure: false },
    DescriptorProfile { material_form: 3, level: LevelRule::Fixed(0.36), gain: 0.62, mix: MixRule::Zero, neutral: NeutralTone::Trim, spatial_form: 3, lamp_closure: false },
    DescriptorProfile { material_form: ARCH_FORM_WALL_TIMBER, level: LevelRule::Fixed(0.36), gain: 0.62, mix: MixRule::Zero, neutral: NeutralTone::Trim, spatial_form: 1, lamp_closure: false },
    DescriptorProfile { material_form: 1, level: LevelRule::Fixed(0.36), gain: 0.62, mix: MixRule::Zero, neutral: NeutralTone::Trim, spatial_form: 1, lamp_closure: false },
    DescriptorProfile { material_form: ARCH_FORM_CROWN_TRIM, level: LevelRule::Trim, gain: 1.16, mix: MixRule::Zero, neutral: NeutralTone::Trim, spatial_form: 0, lamp_closure: false },
    DescriptorProfile { material_form: ARCH_FORM_DARK_REVEAL, level: LevelRule::Fixed(0.07), gain: 0.62, mix: MixRule::Zero, neutral: NeutralTone::Trim, spatial_form: 0, lamp_closure: false },
    DescriptorProfile { material_form: ARCH_FORM_DECAL, level: LevelRule::Fixed(0.42), gain: 0.62, mix: MixRule::Zero, neutral: NeutralTone::Trim, spatial_form: 0, lamp_closure: false },
    DescriptorProfile { material_form: ARCH_FORM_WALL_PANEL, level: LevelRule::Fixed(0.56), gain: 0.62, mix: MixRule::Zero, neutral: NeutralTone::Trim, spatial_form: 9, lamp_closure: false },
    DescriptorProfile { material_form: MATERIAL_FORM_PANEL, level: LevelRule::Fixed(0.56), gain: 0.62, mix: MixRule::Zero, neutral: NeutralTone::Trim, spatial_form: 9, lamp_closure: false },
    DescriptorProfile { material_form: ARCH_FORM_SCREEN, level: LevelRule::Fixed(0.36), gain: 0.62, mix: MixRule::Zero, neutral: NeutralTone::White, spatial_form: 9, lamp_closure: false },
    DescriptorProfile { material_form: ARCH_FORM_RIB, level: LevelRule::Fixed(0.22), gain: 0.62, mix: MixRule::Zero, neutral: NeutralTone::Trim, spatial_form: 5, lamp_closure: false },
    DescriptorProfile { material_form: 5, level: LevelRule::Fixed(0.22), gain: 0.62, mix: MixRule::Zero, neutral: NeutralTone::Trim, spatial_form: 5, lamp_closure: false },
    DescriptorProfile { material_form: ARCH_FORM_ACCENT, level: LevelRule::Fixed(0.42), gain: 0.62, mix: MixRule::Zero, neutral: NeutralTone::Trim, spatial_form: 2, lamp_closure: false },
    DescriptorProfile { material_form: 2, level: LevelRule::Fixed(0.42), gain: 0.62, mix: MixRule::Zero, neutral: NeutralTone::Trim, spatial_form: 2, lamp_closure: false },
    DescriptorProfile { material_form: ARCH_FORM_VENT, level: LevelRule::Fixed(0.56), gain: 0.62, mix: MixRule::Zero, neutral: NeutralTone::Trim, spatial_form: 9, lamp_closure: false },
    DescriptorProfile { material_form: ARCH_FORM_MACHINE, level: LevelRule::Fixed(0.22), gain: 0.62, mix: MixRule::Zero, neutral: NeutralTone::Trim, spatial_form: 9, lamp_closure: false },
    DescriptorProfile { material_form: ARCH_FORM_DOOR, level: LevelRule::Fixed(0.40), gain: 0.62, mix: MixRule::Zero, neutral: NeutralTone::Trim, spatial_form: 11, lamp_closure: false },
    DescriptorProfile { material_form: MATERIAL_FORM_DOOR, level: LevelRule::Fixed(0.40), gain: 0.62, mix: MixRule::Zero, neutral: NeutralTone::Trim, spatial_form: 11, lamp_closure: false },
    DescriptorProfile { material_form: 4, level: LevelRule::Fixed(1.12), gain: 0.62, mix: MixRule::Zero, neutral: NeutralTone::Trim, spatial_form: 4, lamp_closure: false },
    DescriptorProfile { material_form: 6, level: LevelRule::Fixed(0.30), gain: 0.62, mix: MixRule::Zero, neutral: NeutralTone::Trim, spatial_form: 7, lamp_closure: false },
    DescriptorProfile { material_form: ARCH_FORM_FLOOR, level: LevelRule::Fixed(1.12), gain: 0.62, mix: MixRule::Zero, neutral: NeutralTone::Trim, spatial_form: 4, lamp_closure: false },
    DescriptorProfile { material_form: ARCH_FORM_CEILING, level: LevelRule::Fixed(0.125), gain: 0.62, mix: MixRule::Zero, neutral: NeutralTone::Trim, spatial_form: 6, lamp_closure: false },
    DescriptorProfile { material_form: ARCH_FORM_LAMP, level: LevelRule::Fixed(0.16), gain: 0.62, mix: MixRule::Zero, neutral: NeutralTone::Trim, spatial_form: 0, lamp_closure: true },
];

/// Role fallback profile used only when no material form is measured
/// (`material_form == 0`).
pub(crate) const ROLE_FALLBACK_PROFILES: &[(u32, LevelRule, MixRule, NeutralTone, u32, bool)] = &[
    // Unmeasured-form walls default to the coherent masonry lattice, not the
    // flat default noise profile.
    (2, LevelRule::Fixed(0.36), MixRule::Zero, NeutralTone::Trim, 3, false),
    (1, LevelRule::Fixed(1.12), MixRule::Zero, NeutralTone::Trim, 4, false),
    (9, LevelRule::Fixed(1.12), MixRule::Zero, NeutralTone::Trim, 4, false),
    (3, LevelRule::Fixed(0.125), MixRule::Zero, NeutralTone::Trim, 6, false),
    (4, LevelRule::Fixed(0.50), MixRule::Zero, NeutralTone::Trim, 5, false),
    (5, LevelRule::Fixed(0.30), MixRule::Zero, NeutralTone::Trim, 7, false),
    (6, LevelRule::Fixed(0.22), MixRule::Zero, NeutralTone::Trim, 5, false),
    (7, LevelRule::Fixed(0.085), MixRule::Zero, NeutralTone::Trim, 5, false),
    // Luminaires are emitters, not white diffuse cards: keep the fixture
    // body dark/measured while lamp_closure drives emission.
    (8, LevelRule::Fixed(0.16), MixRule::Zero, NeutralTone::Trim, 0, true),
];

pub(crate) fn descriptor_profile(material_form: u32, role: u32) -> DescriptorProfile {
    // Luminaire role carries one optical closure independent of the material
    // form that owns its fixture geometry (a door-form lamp is still a lamp).
    if role == 8 {
        if let Some(&(_, level, mix, neutral, spatial_form, lamp_closure)) =
            ROLE_FALLBACK_PROFILES
                .iter()
                .find(|(candidate, ..)| *candidate == role)
        {
            return DescriptorProfile {
                material_form,
                level,
                gain: 0.62,
                mix,
                neutral,
                spatial_form,
                lamp_closure,
            };
        }
    }
    if let Some(profile) = DESCRIPTOR_PROFILES
        .iter()
        .find(|profile| profile.material_form == material_form)
    {
        return *profile;
    }
    if material_form == 0 {
        if let Some(&(_, level, mix, neutral, spatial_form, lamp_closure)) =
            ROLE_FALLBACK_PROFILES
                .iter()
                .find(|(candidate, ..)| *candidate == role)
        {
            return DescriptorProfile {
                material_form,
                level,
                gain: 0.62,
                mix,
                neutral,
                spatial_form,
                lamp_closure,
            };
        }
    }
    DescriptorProfile {
        material_form,
        level: LevelRule::Fixed(0.36),
        gain: 0.62,
        mix: MixRule::Zero,
        neutral: NeutralTone::Trim,
        spatial_form: 0,
        lamp_closure: false,
    }
}

pub(crate) fn architecture_spatial_data(
    role: u32,
    material_form: u32,
    form_scale: f32,
    rough: f32,
    closure: [f32; 4],
) -> (f32, f32, f32, [f32; 3], SurfaceSpatialData) {
    let profile = descriptor_profile(material_form, role);
    let trim_level = if closure[2].is_finite() && closure[2] >= 0.0 {
        closure[2]
    } else {
        1.0
    };
    let level = match profile.level {
        LevelRule::Fixed(value) => value,
        LevelRule::Trim => trim_level,
    };
    let neutral_mix = match profile.mix {
        MixRule::Zero => 0.0,
        MixRule::TrimMix => clamp01(closure[3]),
        MixRule::Closure0 => clamp01(closure[0]),
    };
    let neutral_color = match profile.neutral {
        NeutralTone::Trim => [0.96, 0.92, 0.84],
        NeutralTone::White => [1.0, 1.0, 1.0],
    };
    let spatial_profile = spatial_form_profile(profile.spatial_form);
    let scale = if form_scale.is_finite() && form_scale > 0.0 {
        form_scale.clamp(0.02, 8.0)
    } else {
        spatial_profile.fallback_scale
    };
    let spatial = SurfaceSpatialData {
        bands: normalized_bands(spatial_profile.bands),
        anisotropy: spatial_profile.anisotropy,
        edge_density: spatial_profile.edge_density,
        contrast: spatial_profile.contrast,
        periodicity_scale: spatial_profile.periodicity_scale,
        component_size_mean: spatial_profile.component_size_mean,
        relief: spatial_profile.relief,
        spatial_roughness: clamp01(rough),
        flow: 0.0,
        form_scale: scale,
        uv: spatial_profile.uv,
    };
    (level, profile.gain, neutral_mix, neutral_color, spatial)
}

/// Compile one exact-architecture carrier into a CPU `rheo_dzog::SurfaceForm`
/// row; all renderer/play consumers pass this one row through
/// [`compile_surface_form`] so the GPU table is derived from the same material
/// law as observed surfaces, objects and actors.
pub fn architecture_surface_form(
    input: &ArchitectureSurfaceInput,
) -> Result<rheo_dzog::surface_form::SurfaceForm, String> {
    architecture_surface_form_with_appearance(
        input,
        &rheo_dzog::tuning::AppearanceConfig::default(),
    )
}

/// Compile an architecture carrier with validated runtime appearance tuning
/// (measured albedo policy and synthesized order style).
pub fn architecture_surface_form_with_appearance(
    input: &ArchitectureSurfaceInput,
    appearance_config: &rheo_dzog::tuning::AppearanceConfig,
) -> Result<rheo_dzog::surface_form::SurfaceForm, String> {
    use rheo_dzog::observed_world::{AppearanceFace, AppearanceRecord, SpatialFormStats};
    use rheo_dzog::provenance::{ProducerRelation, ProvenanceRecord};

    let all_finite = input.albedo.iter().all(|value| value.is_finite())
        && input.form_scale.is_finite()
        && input.roughness.is_finite()
        && input.metallic.is_finite()
        && input.emission.is_finite()
        && input.closure.iter().all(|value| value.is_finite());
    if !all_finite {
        return Err("architecture surface form input is not finite".into());
    }
    if input.metallic < 0.0 || input.metallic > 1.0 || input.roughness < 0.0 || input.roughness > 1.0
    {
        return Err("architecture surface form optics out of range".into());
    }
    if let Some(spatial) = input.spatial {
        spatial.validate()?;
    }
    let closure = [
        clamp01(input.closure[0]),
        input.closure[1].max(0.0),
        input.closure[2].max(0.0),
        clamp01(input.closure[3]),
    ];
    let (level, gain, neutral_mix, neutral_color, spatial) = architecture_spatial_data(
        input.role,
        input.material_form,
        input.form_scale,
        input.roughness,
        closure,
    );
    let seed = [
        clamp01(input.albedo[0]),
        clamp01(input.albedo[1]),
        clamp01(input.albedo[2]),
    ];
    // A measured appearance order means this material p-set already carries
    // measured reflectance/palette; use that albedo directly instead of the
    // descriptor level/gain shaping (which can over-brighten flat floors).
    let measured_order = input
        .order
        .as_ref()
        .is_some_and(|order| !order.is_identity());
    let base = if measured_order && appearance_config.measured_order_direct_albedo {
        [clamp01(seed[0]), clamp01(seed[1]), clamp01(seed[2])]
    } else {
        architecture_albedo(seed, level, gain)
    };
    let mut albedo = [
        clamp01(base[0] + (neutral_color[0] - base[0]) * neutral_mix),
        clamp01(base[1] + (neutral_color[1] - base[1]) * neutral_mix),
        clamp01(base[2] + (neutral_color[2] - base[2]) * neutral_mix),
    ];
    // Flat/fullbright measured captures carry display-referred palettes:
    // align the carrier albedo with the measured palette channel mean so the
    // order palette keeps its absolute source brightness/chroma.
    if measured_order
        && appearance_config.order_palette_absolute
        && let Some(order) = input.order.as_ref()
    {
        let weight_sum: f32 = order.weights.iter().sum();
        if weight_sum > 1.0e-5 {
            let mut mean = [0.0f32; 3];
            for (colour, weight) in order.palette.iter().zip(order.weights.iter()) {
                for channel in 0..3 {
                    mean[channel] += colour[channel] * (*weight / weight_sum);
                }
            }
            albedo = [clamp01(mean[0]), clamp01(mean[1]), clamp01(mean[2])];
        }
    }
    let writes_evidence = input.origin.writes_evidence();
    let producer = if writes_evidence {
        ProducerRelation::ObservedEvidence
    } else {
        ProducerRelation::InferredClosure
    };
    let atlas_slot = if writes_evidence {
        match input.field_atlas {
            Some(tile) if (tile as usize) < FIELD_ATLAS_SLOTS => tile as u16,
            _ => FIELD_ATLAS_SLOTS as u16,
        }
    } else {
        FIELD_ATLAS_SLOTS as u16
    };
    let descriptor = descriptor_profile(input.material_form, input.role);
    let emission = if descriptor.lamp_closure {
        input.emission.max(if closure[1] > 0.0 { closure[1] } else { 0.88 })
    } else {
        input.emission.max(0.0)
    };
    let seed_hash = surface_seed_hash(
        input.material_form as usize,
        input.material_form,
        &[
            input.form_scale.to_bits(),
            input.roughness.to_bits(),
            input.metallic.to_bits(),
            input.albedo[0].to_bits(),
            input.albedo[1].to_bits(),
            input.albedo[2].to_bits(),
            input.emission.to_bits(),
            origin_form_code(input.origin),
            input.generation,
            input.closure[0].to_bits(),
            input.closure[1].to_bits(),
            input.closure[2].to_bits(),
            input.closure[3].to_bits(),
        ],
    );
    let angle = spatial.uv[2];
    let (sin_a, cos_a) = angle.sin_cos();
    let appearance = AppearanceRecord {
        face: AppearanceFace::Reflectance,
        coverage: 1.0,
        uv_u: [cos_a * spatial.uv[0], sin_a * spatial.uv[0], 0.0],
        uv_v: [-sin_a * spatial.uv[1], cos_a * spatial.uv[1], 0.0],
        atlas_owner: 0,
        atlas_slot,
        mip_owner: 0,
        sample_before_form: writes_evidence,
    };
    let prior_spatial = SpatialFormStats {
        band_energy: spatial.bands,
        orientation_anisotropy: spatial.anisotropy,
        edge_density: spatial.edge_density,
        contrast: spatial.contrast,
        periodicity_scale: spatial.periodicity_scale,
        component_size_mean: spatial.component_size_mean,
        relief: spatial.relief,
        roughness: spatial.spatial_roughness,
    };
    // Far-field observed spatial measurements under-resolve micro-contrast;
    // keep measured orientation and roughness in the row, while the named
    // descriptor prior supplies the band/edge/contrast/relief envelope and
    // metric pitch so inferred microdetail does not collapse.
    let measured_spatial = match input.spatial {
        Some(measured) => {
            let mut blended = prior_spatial;
            blended.orientation_anisotropy = measured.orientation_anisotropy;
            blended.roughness = measured.roughness;
            blended.relief = measured.relief.max(prior_spatial.relief);
            let blend = appearance_config.measured_spatial_blend.clamp(0.0, 1.0);
            if blend > 0.0 {
                blended.edge_density =
                    prior_spatial.edge_density * (1.0 - blend)
                        + measured.edge_density * blend;
                blended.contrast =
                    prior_spatial.contrast * (1.0 - blend) + measured.contrast * blend;
                blended.periodicity_scale = prior_spatial.periodicity_scale;
                for band in 0..4 {
                    blended.band_energy[band] = prior_spatial.band_energy[band] * (1.0 - blend)
                        + measured.band_energy[band] * blend;
                }
            }
            blended
        }
        None => prior_spatial,
    };
    let form_scale = spatial.form_scale;
    let form = rheo_dzog::surface_form::SurfaceForm {
        albedo,
        roughness: clamp01(input.roughness).max(clamp01(appearance_config.roughness_min)),
        metallic: clamp01(input.metallic),
        emission,
        form: input.material_form,
        form_scale,
        spatial: measured_spatial,
        order: input.order.unwrap_or_default(),
        order_style: if measured_order {
            appearance_config.style
        } else {
            rheo_dzog::tuning::AppearanceOrderStyle::default()
        },
        appearance,
        coverage: 1.0,
        confidence: 1.0,
        seed: seed_hash,
        provenance: ProvenanceRecord::new(input.origin, producer, input.generation),
    };
    form.validate()?;
    Ok(form)
}

/// Compile one exact-architecture carrier into a surface form row. Role and
/// material-form are host-side indexing hints into the measured surface data;
/// the shader receives data only.
pub fn compile_architecture_surface_form(
    input: &ArchitectureSurfaceInput,
) -> Result<SurfaceFormGpu, String> {
    compile_surface_form(&architecture_surface_form(input)?)
}

/// Convert one unified `rheo_dzog::SurfaceForm` row directly into the GPU
/// table row. Measured albedo, optics, spatial bands, relief, scale, seed and
/// provenance pass through; observed pages are retained only for
/// evidence-writing provenance, and inferred forms always synthesize with no
/// observed page or radiance face.
pub fn compile_surface_form(
    form: &rheo_dzog::surface_form::SurfaceForm,
) -> Result<SurfaceFormGpu, String> {
    use rheo_dzog::observed_world::AppearanceFace;
    form.validate()?;
    let band_sum: f32 = form.spatial.band_energy.iter().sum();
    let bands = if band_sum.is_finite() && band_sum > 1.0e-6 {
        [
            form.spatial.band_energy[0] / band_sum,
            form.spatial.band_energy[1] / band_sum,
            form.spatial.band_energy[2] / band_sum,
            form.spatial.band_energy[3] / band_sum,
        ]
    } else {
        [0.25; 4]
    };
    let form_scale = if form.form_scale.is_finite() && form.form_scale > 0.0 {
        form.form_scale.clamp(0.02, 8.0)
    } else if form.spatial.periodicity_scale.is_finite() && form.spatial.periodicity_scale > 0.0 {
        form.spatial.periodicity_scale.clamp(0.02, 8.0)
    } else {
        0.5
    };
    let atlas_tile = match form.observed_page_slot() {
        Some(tile) if (tile as usize) < FIELD_ATLAS_SLOTS => tile as u32,
        _ => SURFACE_ATLAS_NONE,
    };
    let writes_evidence = form.provenance.origin.writes_evidence();
    let flags = if writes_evidence {
        (if form.appearance.sample_before_form {
            SURFACE_APPEARANCE_SAMPLE_BEFORE_FORM
        } else {
            0
        }) | (u32::from(form.appearance.atlas_owner) << SURFACE_APPEARANCE_ATLAS_OWNER_SHIFT)
    } else {
        0
    };
    let uv_length = |basis: [f32; 3]| -> f32 {
        let length =
            (basis[0] * basis[0] + basis[1] * basis[1] + basis[2] * basis[2]).sqrt();
        if length.is_finite() && length > 1.0e-4 {
            length
        } else {
            1.0
        }
    };
    let angle = if form.appearance.uv_u[0].is_finite() && form.appearance.uv_u[1].is_finite() {
        form.appearance.uv_u[1].atan2(form.appearance.uv_u[0])
    } else {
        0.0
    };
    let face = match form.appearance.face {
        AppearanceFace::Reflectance => SURFACE_FACE_REFLECTANCE,
        AppearanceFace::Radiance => SURFACE_FACE_RADIANCE,
    };
    let order = form.order;
    let weight_sum: f32 = order.weights.iter().sum();
    let mut order_palette = [[1.0f32, 1.0, 1.0, 0.0]; 4];
    if weight_sum > 1.0e-5 && order.weights.iter().all(|w| w.is_finite() && *w >= 0.0) {
        // Match palette mean channel to the measured material albedo. Rec.709
        // luma over-scales saturated blue/cyan motifs (their pattern energy
        // lives in channels luma discounts), turning deep blue brick into
        // electric blue; the channel mean preserves chromatic reflectance.
        let mean_of = |rgb: [f32; 3]| (rgb[0] + rgb[1] + rgb[2]) / 3.0;
        let palette_mean: f32 = (0..4)
            .map(|i| (order.weights[i] / weight_sum) * mean_of(order.palette[i]))
            .sum();
        let target_mean = mean_of(form.albedo).max(1.0e-4);
        let scale = if palette_mean > 1.0e-5 {
            (target_mean / palette_mean).clamp(0.05, 20.0)
        } else {
            1.0
        };
        for i in 0..4 {
            let weight = (order.weights[i] / weight_sum).clamp(0.0, 1.0);
            for c in 0..3 {
                order_palette[i][c] = (order.palette[i][c] * scale).clamp(0.0, 4.0);
            }
            order_palette[i][3] = weight;
        }
    }
    let mut order_grid = [0u32; 16];
    for (index, cell) in order.grid.iter().flatten().enumerate() {
        order_grid[index / 4] |= u32::from(*cell) << ((index % 4) * 8);
    }
    let order_harmonics = [
        [
            order.harmonics[0],
            order.harmonics[1],
            order.harmonics[2],
            order.harmonics[3],
        ],
        [
            order.harmonics[4],
            order.harmonics[5],
            order.harmonics[6],
            order.harmonics[7],
        ],
    ];
    let gpu = SurfaceFormGpu {
        albedo: [
            form.albedo[0],
            form.albedo[1],
            form.albedo[2],
            form.roughness,
        ],
        optics: [
            form.metallic,
            form.emission,
            form_scale,
            form.coverage,
        ],
        bands,
        stats: [
            form.spatial.orientation_anisotropy,
            form.spatial.edge_density,
            form.spatial.contrast,
            form.spatial.periodicity_scale,
        ],
        relief: [
            form.spatial.component_size_mean,
            form.spatial.relief,
            form.spatial.roughness,
            0.0,
        ],
        seed: [
            form.seed,
            origin_form_code(form.provenance.origin),
            u32::from(form.provenance.producer.code()),
            form.provenance.generation,
        ],
        appearance: [
            face,
            atlas_tile,
            flags,
            if writes_evidence {
                u32::from(form.appearance.mip_owner) << SURFACE_APPEARANCE_MIP_OWNER_SHIFT
            } else {
                0
            },
        ],
        uv: [
            uv_length(form.appearance.uv_u),
            uv_length(form.appearance.uv_v),
            angle,
            1.0,
        ],
        order_palette,
        order_field: order.field,
        order_style: [
            form.order_style.cell_scale[0],
            form.order_style.cell_scale[1],
            form.order_style.seam_darkening,
            form.order_style.field_strength,
        ],
        order_style2: [
            form.order_style.tone_mix,
            form.order_style.pattern_gain,
            form.order_style.texel_mix,
            form.order_style.organic_scale,
        ],
        order_structure: order.structure,
        order_texture: order.texture,
        order_grid,
        order_harmonics,
        order_grid_meta: order.grid_meta,
    };
    gpu.validate()?;
    Ok(gpu)
}

/// Observed-support high-pass carrier footprint bounds (mirror room.wgsl F2.3).
/// The detail gain is seed-derived (`LightingClosure.observed_detail_gain`)
/// and uploaded in `holon_params.arch8.y`.
pub const OBSERVED_DETAIL_FOOTPRINT_FULL: f32 = 1.0;
pub const OBSERVED_DETAIL_FOOTPRINT_ZERO: f32 = 3.0;

/// CPU mirror of `observed_detail_keep`: footprint rolloff in source texels
/// per pixel. Full band retention at <= 1 texel/pixel, zero at >= 3.
pub fn observed_detail_keep(texel_foot: f32) -> f32 {
    if !texel_foot.is_finite() || texel_foot <= OBSERVED_DETAIL_FOOTPRINT_FULL {
        return 1.0;
    }
    if texel_foot >= OBSERVED_DETAIL_FOOTPRINT_ZERO {
        return 0.0;
    }
    let t = (texel_foot - OBSERVED_DETAIL_FOOTPRINT_FULL)
        / (OBSERVED_DETAIL_FOOTPRINT_ZERO - OBSERVED_DETAIL_FOOTPRINT_FULL);
    (1.0 - t * t * (3.0 - 2.0 * t)).clamp(0.0, 1.0)
}

/// CPU mirror of the shader's observed-support band-limited high-pass carrier.
/// `hi` and `lo` are the footprint-LOD and next-coarser observed page/field
/// samples. Provenance gates before the residual: inferred supports and zero
/// coverage return zero regardless of the page data.
pub fn observed_detail_residual(
    observed_support: bool,
    coverage: f32,
    texel_foot: f32,
    gain: f32,
    hi: [f32; 3],
    lo: [f32; 3],
) -> [f32; 3] {
    if !observed_support || !coverage.is_finite() {
        return [0.0; 3];
    }
    let coverage = coverage.clamp(0.0, 1.0);
    if coverage <= 0.0 {
        return [0.0; 3];
    }
    let keep = observed_detail_keep(texel_foot);
    if keep <= 0.0 {
        return [0.0; 3];
    }
    let scale = keep * coverage * gain;
    [
        (hi[0] - lo[0]) * scale,
        (hi[1] - lo[1]) * scale,
        (hi[2] - lo[2]) * scale,
    ]
}

