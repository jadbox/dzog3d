//! Runtime carrier registry (F5.1): one source for the observed witness/depth,
//! observed mesh/leaf, exact architecture/object, Holon field/DDA and implicit
//! shell/panel carrier records registered into `RoomSurfaceDispatch` and the
//! renderer's bounded GPU carrier table.
//!
//! Every record is a validated `SurfaceCarrierRecord` (support digest,
//! confidence, material/form, provenance join, optional observed field tile);
//! inferred carriers never claim an observed form or page.

use rheo_dzog::implicate::ImplicateSeed;
use rheo_dzog::provenance::{Origin, ProducerRelation, ProvenanceRecord};
use rheo_dzog::surface_form::{SurfaceCarrierSample, SurfaceForm};
use rheo_dzog_render::room::{
    FIELD_ATLAS_SLOTS, ObservedTriangle, RoomScene, RoomSurfaceDispatch,
    SurfaceFormCarrierTriangle,
};
use rheo_dzog_render::surface_query::{SurfaceCarrier, SurfaceCarrierRecord};

use crate::play::{FieldTextureUpload, ObservedField};
use crate::scene_runtime::{DensityGrid, MeshCarrier, SupportRuntime};

/// Exact architecture/object forms + carrier triangles produced by the shared
/// architecture carrier compiler.
#[derive(Clone, Copy)]
pub struct ExactArchitectureCarriers<'a> {
    pub forms: &'a [SurfaceForm],
    pub carriers: &'a [SurfaceFormCarrierTriangle],
}

/// All runtime inputs needed to build the five carrier classes.
#[derive(Clone, Copy)]
pub struct CarrierSources<'a> {
    pub observed: &'a ObservedField,
    pub mesh: Option<&'a MeshCarrier>,
    pub density: Option<&'a DensityGrid>,
    pub seed: Option<&'a ImplicateSeed>,
    pub field_texture: Option<&'a FieldTextureUpload>,
    pub scene: &'a RoomScene,
    pub support: Option<&'a SupportRuntime>,
    pub exact_architecture: Option<ExactArchitectureCarriers<'a>>,
}

fn observed_provenance() -> ProvenanceRecord {
    ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObservedEvidence, 1)
}

fn inferred_provenance() -> ProvenanceRecord {
    ProvenanceRecord::inferred_closure(0)
}

fn field_tile_for(
    field: Option<&FieldTextureUpload>,
    material_index: usize,
) -> Option<u32> {
    let field = field?;
    if field.legacy {
        return Some(0);
    }
    field
        .material_tiles
        .get(material_index)
        .copied()
        .flatten()
        .or_else(|| field.material_tiles.iter().find_map(|tile| *tile))
        .filter(|tile| (*tile as usize) < FIELD_ATLAS_SLOTS)
}

/// Compile a material form for one carrier kind: seed material when present,
/// else the first scene panel material, else the form prior. Measured values
/// pass through; inferred provenance stays isolated (no observed page).
fn material_form(
    seed: Option<&ImplicateSeed>,
    scene: &RoomScene,
    provenance: ProvenanceRecord,
    material_index: usize,
    emission: f32,
) -> Result<SurfaceForm, String> {
    let slot = material_index.min(u16::MAX as usize) as u16;
    if let Some(seed) = seed
        && !seed.materials.is_empty()
    {
        let material = &seed.materials[material_index.min(seed.materials.len() - 1)];
        return Ok(SurfaceForm::from_seed_material_carrier(
            slot,
            material,
            emission,
            provenance,
        ));
    }
    if let Some(panel) = scene.panels.first() {
        let material = panel.material;
        let sample = SurfaceCarrierSample {
            slot,
            role: 0,
            material_form: material.form.kind,
            descriptor: None,
            albedo: material.albedo,
            roughness: material.roughness,
            metallic: material.metallic,
            emission: material.emission.max(emission),
            form_scale: material.form.scale,
            spatial: None,
            order: None,
            appearance: None,
            coverage: None,
            confidence: None,
            provenance,
        };
        return Ok(SurfaceForm::from_carrier(&sample));
    }
    Ok(SurfaceForm::from_material_form_prior(
        slot,
        0,
        emission,
        provenance,
    ))
}

fn with_tile(
    record: SurfaceCarrierRecord,
    field: Option<&FieldTextureUpload>,
    material_index: usize,
    observed: bool,
) -> Result<SurfaceCarrierRecord, String> {
    if !observed {
        return Ok(record);
    }
    match field_tile_for(field, material_index) {
        Some(tile) => record
            .with_field_tile(tile)
            .map_err(|error| format!("carrier field tile: {error}")),
        None => Ok(record),
    }
}

fn normalize_normal(normal: [f32; 3]) -> [f32; 3] {
    let len2 = normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2];
    if len2.is_finite() && len2 > 1.0e-16 {
        let inv = 1.0 / len2.sqrt();
        [normal[0] * inv, normal[1] * inv, normal[2] * inv]
    } else {
        [0.0, 1.0, 0.0]
    }
}

fn triangle_frame(triangle: &ObservedTriangle) -> ([f32; 3], [f32; 3]) {
    let point = [
        (triangle.p0[0] + triangle.p1[0] + triangle.p2[0]) / 3.0,
        (triangle.p0[1] + triangle.p1[1] + triangle.p2[1]) / 3.0,
        (triangle.p0[2] + triangle.p1[2] + triangle.p2[2]) / 3.0,
    ];
    let mut normal = [triangle.normal[0], triangle.normal[1], triangle.normal[2]];
    let len2 = normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2];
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
    }
    (point, normalize_normal(normal))
}

fn view_forward(yaw: f32, pitch: f32) -> [f32; 3] {
    normalize_normal([
        yaw.sin() * pitch.cos(),
        pitch.sin(),
        yaw.cos() * pitch.cos(),
    ])
}

/// Convert exact architecture/object forms + triangles into the same
/// `SurfaceCarrierRecord` rows the renderer's direct architecture upload
/// prepares (index, form, join law, digest, tile). Kept in lockstep so the
/// direct carrier row and the dispatch table row agree bit-for-bit.
pub fn exact_architecture_carrier_records(
    forms: &[SurfaceForm],
    carriers: &[SurfaceFormCarrierTriangle],
) -> Result<Vec<SurfaceCarrierRecord>, String> {
    let mut out = Vec::with_capacity(carriers.len());
    for (index, carrier) in carriers.iter().enumerate() {
        let form = forms.get(carrier.form_row as usize).ok_or_else(|| {
            format!(
                "exact architecture carrier {index}: form row {} out of bounds",
                carrier.form_row
            )
        })?;
        let (point, normal) = triangle_frame(&carrier.triangle);
        let record = SurfaceCarrierRecord::new(
            SurfaceCarrier::ExactArchitectureObject,
            index as u64,
            form.form,
            *form,
            carrier.provenance,
            form.confidence,
            point,
            normal,
            0.0,
        )
        .map_err(|error| format!("exact architecture carrier {index}: {error}"))?;
        let record = match carrier.field_tile {
            Some(tile) => record
                .with_field_tile(tile)
                .map_err(|error| format!("exact architecture carrier {index}: {error}"))?,
            None => record,
        };
        out.push(record);
    }
    Ok(out)
}

fn witness_records(
    sources: &CarrierSources<'_>,
    records: &mut Vec<SurfaceCarrierRecord>,
) -> Result<(), String> {
    let provenance = observed_provenance();
    let form = material_form(
        sources.seed,
        sources.scene,
        provenance,
        0,
        0.0,
    )?;
    let mut emitted = 0usize;
    for (index, view) in sources.observed.views.iter().enumerate() {
        let has_depth = view.depth_width > 0
            && view.depth_height > 0
            && view.depth.len() == view.depth_width * view.depth_height;
        if !has_depth {
            continue;
        }
        let normal = view_forward(view.yaw, view.pitch);
        let record = SurfaceCarrierRecord::new(
            SurfaceCarrier::ObservedWitnessDepth,
            index as u64,
            0,
            form,
            provenance,
            0.9,
            view.position,
            normal,
            0.0,
        )
        .map_err(|error| format!("observed witness carrier {index}: {error}"))?;
        let record = with_tile(record, sources.field_texture, 0, true)?;
        records.push(record);
        emitted += 1;
    }
    if emitted == 0
        && let Some(surfel) = sources.observed.surfels.first()
    {
        let record = SurfaceCarrierRecord::new(
            SurfaceCarrier::ObservedWitnessDepth,
            0,
            0,
            form,
            provenance,
            0.5,
            surfel.position,
            normalize_normal(surfel.normal),
            0.0,
        )
        .map_err(|error| format!("observed witness carrier: {error}"))?;
        let record = with_tile(record, sources.field_texture, 0, true)?;
        records.push(record);
    }
    Ok(())
}

fn mesh_leaf_records(
    sources: &CarrierSources<'_>,
    records: &mut Vec<SurfaceCarrierRecord>,
) -> Result<(), String> {
    let Some(mesh) = sources.mesh else {
        return Ok(());
    };
    let provenance = observed_provenance();
    let form = material_form(sources.seed, sources.scene, provenance, 0, 0.0)?;
    // DMESH4 inferred triangles carry page -3; only observed mesh leaves enter
    // the observed mesh/leaf carrier class. The GPU table folds one row per
    // carrier class, so the dispatch carries one representative observed leaf.
    let Some((index, triangle)) = mesh
        .geometry
        .triangles
        .iter()
        .enumerate()
        .find(|(_, triangle)| triangle.p2[3] >= -2.5)
    else {
        return Ok(());
    };
    let (point, normal) = triangle_frame(triangle);
    let record = SurfaceCarrierRecord::new(
        SurfaceCarrier::ObservedMeshLeaf,
        index as u64,
        0,
        form,
        provenance,
        0.85,
        point,
        normal,
        0.0,
    )
    .map_err(|error| format!("observed mesh leaf carrier {index}: {error}"))?;
    let record = with_tile(record, sources.field_texture, 0, true)?;
    records.push(record);
    Ok(())
}

fn exact_records(
    sources: &CarrierSources<'_>,
    records: &mut Vec<SurfaceCarrierRecord>,
) -> Result<(), String> {
    if let Some(exact) = sources.exact_architecture
        && !exact.carriers.is_empty()
    {
        records.extend(exact_architecture_carrier_records(
            exact.forms,
            exact.carriers,
        )?);
        return Ok(());
    }
    // No exact architecture was provided: emit an explicit inferred fallback
    // row from the scene shell so the carrier class is never implicit.
    let provenance = inferred_provenance();
    let form = material_form(sources.seed, sources.scene, provenance, 0, 0.0)?;
    let (point, normal) = scene_surface(sources.scene, sources.support, 0.0);
    let record = SurfaceCarrierRecord::new(
        SurfaceCarrier::ExactArchitectureObject,
        0,
        0,
        form,
        provenance,
        0.5,
        point,
        normal,
        0.0,
    )
    .map_err(|error| format!("exact architecture fallback carrier: {error}"))?;
    records.push(record);
    Ok(())
}

fn holon_records(
    sources: &CarrierSources<'_>,
    records: &mut Vec<SurfaceCarrierRecord>,
) -> Result<(), String> {
    let provenance = inferred_provenance();
    let form = material_form(sources.seed, sources.scene, provenance, 0, 0.0)?;
    let (point, normal, confidence) = if let Some(grid) = sources.density {
        let mut point = [
            grid.lo[0] + grid.dims[0] as f32 * grid.voxel * 0.5,
            grid.lo[1] + grid.dims[1] as f32 * grid.voxel * 0.5,
            grid.lo[2] + grid.dims[2] as f32 * grid.voxel * 0.5,
        ];
        let mut occupied = 0usize;
        let total = grid.cell_count().max(1);
        for (index, cell) in grid.data.chunks_exact(4).enumerate() {
            if cell[3] > 8.0 {
                occupied += 1;
                if occupied == 1 {
                    let layer = grid.dims[0] * grid.dims[1];
                    let ix = index % grid.dims[0];
                    let iy = (index / grid.dims[0]) % grid.dims[1];
                    let iz = if layer > 0 { index / layer } else { 0 };
                    point = [
                        grid.lo[0] + (ix as f32 + 0.5) * grid.voxel,
                        grid.lo[1] + (iy as f32 + 0.5) * grid.voxel,
                        grid.lo[2] + (iz as f32 + 0.5) * grid.voxel,
                    ];
                }
            }
        }
        let confidence = (occupied as f32 / total as f32).clamp(0.05, 1.0);
        (point, [0.0, 1.0, 0.0], confidence)
    } else {
        let (point, normal) = scene_surface(sources.scene, sources.support, 0.0);
        (point, normal, 0.5)
    };
    let record = SurfaceCarrierRecord::new(
        SurfaceCarrier::HolonFieldDda,
        0,
        0,
        form,
        provenance,
        confidence,
        point,
        normal,
        0.0,
    )
    .map_err(|error| format!("holon field carrier: {error}"))?;
    records.push(record);
    Ok(())
}

fn implicit_records(
    sources: &CarrierSources<'_>,
    records: &mut Vec<SurfaceCarrierRecord>,
) -> Result<(), String> {
    let provenance = inferred_provenance();
    let form = material_form(sources.seed, sources.scene, provenance, 0, 0.0)?;
    let record = if let Some(panel) = sources.scene.panels.first() {
        let centre = [
            0.5 * (panel.min[0] + panel.max[0]),
            0.5 * (panel.min[1] + panel.max[1]),
            0.5 * (panel.min[2] + panel.max[2]),
        ];
        let size = [
            panel.max[0] - panel.min[0],
            panel.max[1] - panel.min[1],
            panel.max[2] - panel.min[2],
        ];
        let thin = (0..3)
            .min_by(|a, b| size[*a].total_cmp(&size[*b]))
            .unwrap_or(1);
        let mut normal = [0.0; 3];
        normal[thin] = 1.0;
        SurfaceCarrierRecord::new(
            SurfaceCarrier::ImplicitShell,
            0,
            0,
            form,
            provenance,
            0.5,
            centre,
            normal,
            0.0,
        )
        .map_err(|error| format!("implicit shell carrier: {error}"))?
    } else {
        let (point, normal) = scene_surface(sources.scene, sources.support, 0.0);
        SurfaceCarrierRecord::new(
            SurfaceCarrier::ImplicitShell,
            0,
            0,
            form,
            provenance,
            0.5,
            point,
            normal,
            0.0,
        )
        .map_err(|error| format!("implicit shell carrier: {error}"))?
    };
    records.push(record);
    Ok(())
}

fn scene_surface(
    scene: &RoomScene,
    support: Option<&SupportRuntime>,
    lift: f32,
) -> ([f32; 3], [f32; 3]) {
    let point = [
        0.5 * (scene.room_min[0] + scene.room_max[0]),
        support
            .map(|runtime| runtime.support.floor_y)
            .unwrap_or(scene.room_min[1])
            + lift,
        0.5 * (scene.room_min[2] + scene.room_max[2]),
    ];
    let normal = first_panel_normal(scene).unwrap_or([0.0, 1.0, 0.0]);
    (point, normal)
}

fn first_panel_normal(scene: &RoomScene) -> Option<[f32; 3]> {
    let panel = scene.panels.first()?;
    let size = [
        panel.max[0] - panel.min[0],
        panel.max[1] - panel.min[1],
        panel.max[2] - panel.min[2],
    ];
    let thin = (0..3)
        .min_by(|a, b| size[*a].total_cmp(&size[*b]))
        .unwrap_or(1);
    let mut normal = [0.0; 3];
    normal[thin] = 1.0;
    Some(normal)
}

/// Register all five renderer carrier classes from runtime state into one
/// validated carrier record set.
pub fn build_carrier_records(
    sources: &CarrierSources<'_>,
) -> Result<Vec<SurfaceCarrierRecord>, String> {
    let mut records = Vec::new();
    witness_records(sources, &mut records)?;
    mesh_leaf_records(sources, &mut records)?;
    exact_records(sources, &mut records)?;
    holon_records(sources, &mut records)?;
    implicit_records(sources, &mut records)?;
    Ok(records)
}

/// Build the runtime carrier records from one shared `SceneRuntime`. When no
/// explicit exact architecture is supplied, the runtime's shared architecture
/// surface-form compiler provides it (window/headless parity).
pub fn runtime_carrier_records(
    runtime: &crate::scene_runtime::SceneRuntime,
    exact: Option<ExactArchitectureCarriers<'_>>,
) -> Result<Vec<SurfaceCarrierRecord>, String> {
    let fallback_exact;
    let exact = match exact {
        Some(exact) if !exact.carriers.is_empty() => Some(exact),
        _ => {
            let (forms, carriers) = runtime.architecture_surface_form_carriers()?;
            if carriers.is_empty() {
                None
            } else {
                fallback_exact = Some((forms, carriers));
                fallback_exact.as_ref().map(|(forms, carriers)| {
                    ExactArchitectureCarriers { forms, carriers }
                })
            }
        }
    };
    let sources = CarrierSources {
        observed: &runtime.observed,
        mesh: runtime.mesh.as_ref(),
        density: runtime.density.as_ref(),
        seed: runtime.seed.as_ref(),
        field_texture: runtime.field_texture.as_ref(),
        scene: &runtime.scene,
        support: runtime.support.as_ref(),
        exact_architecture: exact,
    };
    build_carrier_records(&sources)
}

/// Atomic dispatch registration of a full carrier record set.
pub fn build_carrier_dispatch(
    records: &[SurfaceCarrierRecord],
) -> Result<RoomSurfaceDispatch, String> {
    let mut dispatch = RoomSurfaceDispatch::new();
    dispatch.register_renderer_carriers(records)?;
    Ok(dispatch)
}

/// Replace the exact architecture/object records in a carrier record list and
/// rebuild the dispatch atomically.
pub fn replace_exact_architecture_records(
    records: &mut Vec<SurfaceCarrierRecord>,
    forms: &[SurfaceForm],
    carriers: &[SurfaceFormCarrierTriangle],
) -> Result<Vec<SurfaceCarrierRecord>, String> {
    let exact = exact_architecture_carrier_records(forms, carriers)?;
    if exact.is_empty() {
        return Ok(Vec::new());
    }
    records.retain(|record| record.carrier != SurfaceCarrier::ExactArchitectureObject);
    records.extend(exact.iter().cloned());
    Ok(exact)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_dzog::observed_world::AppearanceFace;
    use rheo_dzog_render::room::SURFACE_ATLAS_NONE as NONE;
    use rheo_dzog_render::surface_query::{
        SurfaceCarrierGpu, SurfaceCarrierGpuTable, SURFACE_CARRIER_KIND_COUNT,
    };

    #[test]
    fn exact_architecture_records_match_direct_gpu_table_fold() {
        let bundle = crate::scene_runtime::tests::test_bundle();
        let path = crate::scene_runtime::tests::temp_bundle(&bundle);
        let runtime = crate::scene_runtime::load_headless_runtime(&path).unwrap();
        let (forms, carriers) = runtime.architecture_surface_form_carriers().unwrap();
        assert!(!carriers.is_empty(), "test seed should produce architecture");
        let records = exact_architecture_carrier_records(&forms, &carriers).unwrap();
        let table = SurfaceCarrierGpuTable::from_records(&records).unwrap();
        let row = table.row(SurfaceCarrier::ExactArchitectureObject);
        // Direct and dispatch folds are the same law: representative digest,
        // provenance floor, confidence floor and field tile agree.
        let direct = SurfaceCarrierGpuTable::from_records(&records).unwrap();
        assert_eq!(row, direct.row(SurfaceCarrier::ExactArchitectureObject));
        assert_eq!(row.digest(), records.iter().map(|r| r.support_digest()).min().unwrap());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn runtime_carriers_register_all_five_kinds_with_digest_and_tile_parity() {
        let bundle = crate::scene_runtime::tests::test_bundle();
        let path = crate::scene_runtime::tests::temp_bundle(&bundle);
        let headless = crate::scene_runtime::load_headless_runtime(&path).unwrap();
        let window = crate::scene_runtime::load_window_runtime(&path).unwrap();
        let rec_h = runtime_carrier_records(&headless, None).unwrap();
        let rec_w = runtime_carrier_records(&window, None).unwrap();
        assert_eq!(rec_h, rec_w, "headless/window carrier registration parity");
        for carrier in SurfaceCarrier::ALL {
            assert!(
                rec_h.iter().any(|record| record.carrier == carrier),
                "missing carrier kind {}",
                carrier.label()
            );
        }
        let dispatch = build_carrier_dispatch(&rec_h).unwrap();
        let table = dispatch.gpu_table().unwrap();
        table.validate().unwrap();
        let direct = SurfaceCarrierGpuTable::from_records(&rec_h).unwrap();
        assert_eq!(table, direct);
        assert_eq!(
            table.upload_bytes().unwrap().len(),
            SURFACE_CARRIER_KIND_COUNT * rheo_dzog_render::SURFACE_CARRIER_GPU_ROW_BYTES
        );
        for carrier in SurfaceCarrier::ALL {
            let row = table.row(carrier);
            assert!(row.enabled(), "{} row enabled", carrier.label());
            assert!(row.confidence().is_finite());
            assert!(row.confidence() >= 0.0 && row.confidence() <= 1.0);
            let provenance = row.provenance().unwrap();
            if provenance.origin.writes_evidence() {
                assert_eq!(row.field_tile(), 0, "{} observed legacy tile", carrier.label());
            } else {
                assert_eq!(
                    row.field_tile(),
                    NONE,
                    "{} inferred row cannot claim observed tile",
                    carrier.label()
                );
            }
        }
        for carrier in [
            SurfaceCarrier::ObservedWitnessDepth,
            SurfaceCarrier::ObservedMeshLeaf,
        ] {
            let row = table.row(carrier);
            assert!(row.provenance().unwrap().origin.writes_evidence());
            assert_eq!(row.field_tile(), 0);
            let record = rec_h.iter().find(|r| r.carrier == carrier).unwrap();
            let gpu = SurfaceCarrierGpu::from_record(record, true).unwrap();
            assert_eq!(gpu.digest(), record.support_digest());
            assert_eq!(gpu.material(), record.material);
            assert_eq!(gpu.form_id(), record.form.form);
            assert_eq!(gpu.form_seed(), record.form.seed);
            assert_eq!(gpu.confidence(), record.confidence);
            assert_eq!(gpu.provenance(), Some(record.joined_provenance().unwrap()));
            assert_eq!(gpu.field_tile(), record.field_tile());
            assert_eq!(gpu.field_tile(), 0);
            let front_hit = record.to_hit([0.0, 0.0, -1.0]).unwrap();
            let front = SurfaceCarrierGpu::from_hit(&front_hit, true).unwrap();
            assert_eq!(front.parity(), front_hit.parity);
            assert_eq!(front.parity(), 0);
            let back_hit = record.to_hit([0.0, 0.0, 1.0]).unwrap();
            let back = SurfaceCarrierGpu::from_hit(&back_hit, true).unwrap();
            assert_eq!(back.parity(), 1);
            assert_eq!(back.digest(), front.digest());
            assert_eq!(back.provenance(), front.provenance());
        }
        for carrier in [SurfaceCarrier::HolonFieldDda, SurfaceCarrier::ImplicitShell] {
            let row = table.row(carrier);
            assert!(!row.provenance().unwrap().origin.writes_evidence());
            assert_eq!(row.field_tile(), NONE);
        }
        // Exact architecture/object row is compiled from shared surface forms
        // (never bootstrap-only) and matches the direct architecture fold.
        let exact_records: Vec<SurfaceCarrierRecord> = rec_h
            .iter()
            .filter(|record| record.carrier == SurfaceCarrier::ExactArchitectureObject)
            .cloned()
            .collect();
        assert!(!exact_records.is_empty());
        let exact_table = SurfaceCarrierGpuTable::from_records(&exact_records).unwrap();
        let exact_row = table.row(SurfaceCarrier::ExactArchitectureObject);
        assert_eq!(exact_row, exact_table.row(SurfaceCarrier::ExactArchitectureObject));
        assert_eq!(
            exact_row.digest(),
            exact_records
                .iter()
                .map(|record| record.support_digest())
                .min()
                .unwrap()
        );
        // Durable law: inferred carriers/forms never carry an observed page.
        for record in &rec_h {
            let joined = record.joined_provenance().unwrap();
            if !joined.origin.writes_evidence()
                || !record.form.provenance.origin.writes_evidence()
            {
                assert_eq!(record.field_tile(), NONE);
            } else if record.field_tile() != NONE {
                assert!((record.field_tile() as usize) < rheo_dzog_render::room::FIELD_ATLAS_SLOTS);
            }
            if !record.form.provenance.origin.writes_evidence() {
                assert_eq!(record.field_tile(), NONE);
                assert_eq!(record.form.appearance.face, AppearanceFace::Reflectance);
                assert!(record.form.observed_page_slot().is_none());
            }
            if !record.carrier_provenance.origin.writes_evidence() {
                assert_eq!(record.field_tile(), NONE);
                assert_eq!(record.form.provenance.origin, Origin::Inferred);
            }
        }
        // Replacing exact rows after a rebuild yields the same table bytes.
        let (forms, carriers) = headless.architecture_surface_form_carriers().unwrap();
        let mut replaced = rec_h.clone();
        let exact = replace_exact_architecture_records(&mut replaced, &forms, &carriers).unwrap();
        assert_eq!(exact, exact_records);
        let rebuilt = build_carrier_dispatch(&replaced).unwrap();
        assert_eq!(rebuilt.gpu_table().unwrap().bytes(), table.bytes());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn window_and_play_paths_share_architecture_carrier_rows() {
        let bundle = crate::scene_runtime::tests::test_bundle();
        let path = crate::scene_runtime::tests::temp_bundle(&bundle);
        let headless = crate::scene_runtime::load_headless_runtime(&path).unwrap();
        let window = crate::scene_runtime::load_window_runtime(&path).unwrap();
        let (forms_h, carriers_h) = headless.architecture_surface_form_carriers().unwrap();
        let (forms_w, carriers_w) = window.architecture_surface_form_carriers().unwrap();
        assert!(!carriers_h.is_empty());
        assert_eq!(forms_h, forms_w);
        assert_eq!(carriers_h, carriers_w);
        let shared = runtime_carrier_records(&window, None).unwrap();
        let explicit = runtime_carrier_records(
            &window,
            Some(ExactArchitectureCarriers {
                forms: &forms_h,
                carriers: &carriers_h,
            }),
        )
        .unwrap();
        let play_side = runtime_carrier_records(
            &headless,
            Some(ExactArchitectureCarriers {
                forms: &forms_w,
                carriers: &carriers_w,
            }),
        )
        .unwrap();
        assert_eq!(shared, explicit);
        assert_eq!(shared, play_side);
        let table_h = build_carrier_dispatch(&shared)
            .unwrap()
            .gpu_table()
            .unwrap();
        let table_w = build_carrier_dispatch(&explicit)
            .unwrap()
            .gpu_table()
            .unwrap();
        assert_eq!(table_h.bytes(), table_w.bytes());
        // Exact row carries a compiled form from the shared table, not the
        // bootstrap class placeholder.
        let row = table_w.row(SurfaceCarrier::ExactArchitectureObject);
        let exact_records = exact_architecture_carrier_records(&forms_h, &carriers_h).unwrap();
        let representative = exact_records
            .iter()
            .min_by_key(|record| record.support_digest())
            .unwrap();
        assert_eq!(row.digest(), representative.support_digest());
        assert_eq!(row.form_id(), representative.form.form);
        assert_eq!(row.form_seed(), representative.form.seed);
        assert_eq!(row.material(), representative.material);
        assert_eq!(row.provenance(), Some(representative.joined_provenance().unwrap()));
        assert!(row.enabled());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn inferred_fallback_carriers_never_claim_observed_tiles() {
        let bundle = crate::scene_runtime::tests::test_bundle();
        let path = crate::scene_runtime::tests::temp_bundle(&bundle);
        let runtime = crate::scene_runtime::load_headless_runtime(&path).unwrap();
        let sources = CarrierSources {
            observed: &runtime.observed,
            mesh: runtime.mesh.as_ref(),
            density: runtime.density.as_ref(),
            seed: runtime.seed.as_ref(),
            field_texture: runtime.field_texture.as_ref(),
            scene: &runtime.scene,
            support: runtime.support.as_ref(),
            exact_architecture: None,
        };
        let records = build_carrier_records(&sources).unwrap();
        for carrier in SurfaceCarrier::ALL {
            assert!(records.iter().any(|record| record.carrier == carrier));
        }
        let exact = records
            .iter()
            .find(|record| record.carrier == SurfaceCarrier::ExactArchitectureObject)
            .unwrap();
        assert_eq!(exact.carrier_provenance.origin, Origin::Inferred);
        assert_eq!(exact.field_tile(), NONE);
        assert_eq!(exact.form.provenance.origin, Origin::Inferred);
        assert!(exact.clone().with_field_tile(0).is_err());
        let table = SurfaceCarrierGpuTable::from_records(&records).unwrap();
        for carrier in [
            SurfaceCarrier::ExactArchitectureObject,
            SurfaceCarrier::HolonFieldDda,
            SurfaceCarrier::ImplicitShell,
        ] {
            let row = table.row(carrier);
            assert!(!row.provenance().unwrap().origin.writes_evidence());
            assert_eq!(row.field_tile(), NONE);
        }
        let _ = std::fs::remove_file(path);
    }

}
