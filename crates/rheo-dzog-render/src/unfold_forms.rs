//! The one-blueprint bridge for the seed's neutral `FormSpec` patches.
//!
//! The seed owns the geometry relation. The renderer turns each patch into a
//! `HolonForm::Panel`; `HolonBlueprint::project` then builds the one complex,
//! one support and one panel projection. Observed patches carry their observed
//! texel; inferred patches carry no sample. Contact density darkens the panel
//! edge as a first contact-AO/bevel projection.

use rheo_dzog::implicate::{ImplicateSeed, SeedMaterial};
use rheo_dzog::provenance::Origin;
use rheo_dzog::unfoldment::UnfoldedBrick;

use crate::blueprint::{BlueprintMaterial, HolonBlueprint, HolonForm, HolonPart};

/// Build the one blueprint from the completed seed brick. The brick's forms
/// are already the global-plane projection of the one complex; this bridge
/// only maps their neutral form to the renderer's one blueprint.
pub fn forms_blueprint(
    brick: &UnfoldedBrick,
    seed: &ImplicateSeed,
) -> Result<HolonBlueprint, String> {
    let cell = brick.support.cell;
    let min = brick.support.origin;
    let max = [
        min[0] + brick.support.dims[0] as f32 * cell,
        min[1] + brick.support.dims[1] as f32 * cell,
        min[2] + brick.support.dims[2] as f32 * cell,
    ];
    let mut blueprint = HolonBlueprint::new(min, max, cell)?;
    // Per-cell dihedral contact crease strength from |P_i ∧ P_j| (|n_i × n_j|).
    let mut crease_by_cell: std::collections::HashMap<[i32; 3], f32> =
        std::collections::HashMap::new();
    for contact in brick.complex.contacts() {
        let (Some(ra), Some(rb)) = (brick.complex.get(contact.a), brick.complex.get(contact.b))
        else {
            continue;
        };
        let (Some(pa), Some(pb)) = (ra.planes().first(), rb.planes().first()) else {
            continue;
        };
        let na = pa.normal();
        let nb = pb.normal();
        let cx = na[1] * nb[2] - na[2] * nb[1];
        let cy = na[2] * nb[0] - na[0] * nb[2];
        let cz = na[0] * nb[1] - na[1] * nb[0];
        let wedge = (cx * cx + cy * cy + cz * cz).sqrt().clamp(0.0, 1.0);
        if wedge > 0.15 {
            let ea = crease_by_cell.entry(contact.a).or_insert(0.0);
            *ea = ea.max(wedge);
            let eb = crease_by_cell.entry(contact.b).or_insert(0.0);
            *eb = eb.max(wedge);
        }
    }
    let fallback_ao = (1.0 - (brick.complex.contacts().len() as f32 / brick.forms.len().max(1) as f32) * 0.08)
        .clamp(0.65, 1.0);
    for form in &brick.forms {
        let source = seed
            .materials
            .get(form.material as usize)
            .copied()
            .unwrap_or(SeedMaterial {
                albedo: [0.5; 3],
                roughness: 0.8,
                form: 0,
                weight: 1.0,
            });
        let observed = matches!(form.provenance, Origin::Observed);
        let base_color = if observed {
            source.albedo
        } else {
            rheo_dzog::unfoldment::eval_appearance(
                &seed.materials,
                &seed.appearance,
                form.material,
                form.center,
            )
        };
        let sample = observed.then_some([
            (base_color[0].clamp(0.0, 1.0) * 255.0).round() as u8,
            (base_color[1].clamp(0.0, 1.0) * 255.0).round() as u8,
            (base_color[2].clamp(0.0, 1.0) * 255.0).round() as u8,
        ]);
        let cell_key = [
            ((form.center[0] - min[0]) / cell).floor() as i32,
            ((form.center[1] - min[1]) / cell).floor() as i32,
            ((form.center[2] - min[2]) / cell).floor() as i32,
        ];
        let local_crease = crease_by_cell.get(&cell_key).copied().unwrap_or(0.0);
        let contact_ao = if local_crease > 0.0 {
            (1.0 - 0.35 * local_crease).clamp(0.55, 1.0)
        } else {
            fallback_ao
        };
        let shade = if observed { 1.0 } else { contact_ao };
        let mut material = BlueprintMaterial {
            albedo: [
                base_color[0] * shade,
                base_color[1] * shade,
                base_color[2] * shade,
            ],
            roughness: source.roughness,
            ..BlueprintMaterial::default()
        };
        material.pattern = 2;
        let distinction = if observed {
            [1.0, 1.0, 0.0, 1.0]
        } else {
            [0.8, 0.8, 0.0, 1.0]
        };
        blueprint.push(HolonPart {
            form: HolonForm::Panel {
                center: form.center,
                normal: form.normal,
                tangent_u: form.tangent_u,
                tangent_v: form.tangent_v,
                half_extent: form.half_extent,
                sample,
            },
            material_id: form.material as u32,
            material,
            provenance: form.provenance,
            distinction,
            memory_slot: 0,
        });
    }
    Ok(blueprint)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_dzog::holon::{HolonComplex, HolonSupport};
    use rheo_dzog::implicate::{
        ImplicateSeed, SeedBounds, SeedMaterial,
    };
    use rheo_dzog::provenance::Origin;
    use rheo_dzog::unfoldment::{
        BrickKey, FormSpec, UnfoldStats, UnfoldedBrick,
    };

    #[test]
    fn bridge_keeps_one_support_and_observed_samples() {
        let support = HolonSupport::new([8, 8, 8], [0.0, 0.0, 0.0], 0.25).unwrap();
        let bounds = SeedBounds::new([0.0; 3], [2.0; 3]).unwrap();
        let mut seed = ImplicateSeed::new(0.25, bounds, 4, [0u8; 32]).unwrap();
        seed.push_material(SeedMaterial {
            albedo: [0.4, 0.3, 0.2],
            roughness: 0.7,
            form: 0,
            weight: 1.0,
        })
        .unwrap();
        let brick = UnfoldedBrick {
            key: BrickKey::new(0, 0, 0),
            support,
            complex: HolonComplex::new(support),
            forms: vec![FormSpec {
                center: [1.0, 1.0, 1.0],
                normal: [0.0, 1.0, 0.0],
                tangent_u: [1.0, 0.0, 0.0],
                tangent_v: [0.0, 0.0, 1.0],
                half_extent: [1.0, 1.0],
                material: 0,
                provenance: Origin::Observed,
                regions: 1,
                appearance: None,
            }],
            stats: UnfoldStats::default(),
        };
        let blueprint = forms_blueprint(&brick, &seed).unwrap();
        let projection = blueprint.project().unwrap();
        assert_eq!(projection.panels.len(), 1);
        assert!(projection.panels[0].sample.is_some());
        // One visible patch covers many support cells; the one complex is
        // the support projection, not a one-cell-per-panel list.
        assert!(projection.complex.len() > 0);
        assert_eq!(projection.stats.panels, 1);
    }
}
