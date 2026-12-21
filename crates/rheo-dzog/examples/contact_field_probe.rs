//! Contact-field measurement probe: compile canonical Q2/Pac-Man seeds into one
//! p-set/contact field and report topology, channel and chart metrics.

use rheo_dzog::contact_field::compile_contact_field;
use rheo_dzog::implicate::ImplicateSeed;
use rheo_holomovement::{RegionId, chart_geometry, local_chart};
use sha2::{Digest, Sha256};

fn main() -> Result<(), String> {
    let mut worlds = serde_json::Map::new();
    for (name, path) in [
        ("q2_clean3", "/mnt/storage/opencode/e3t_rebuild/q2_clean3/seed.seed"),
        ("pacman_30", "/mnt/storage/opencode/e3t_rebuild/pacman_30/seed.seed"),
    ] {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let seed = ImplicateSeed::decode(&bytes)?;
        let field = compile_contact_field(&seed)?;
        let summary = field.summary();
        let ids: Vec<RegionId> = field.complex.regions.keys().copied().collect();
        let chart = match local_chart(&field.complex.contact, &ids, 8) {
            Ok(chart) => serde_json::json!({
                "status": "ok",
                "dimension": chart.dimension,
                "neighbor_distance_cv": chart.neighbor_distance_cv
            }),
            Err(error) => serde_json::json!({"status": "refused", "error": format!("{error:?}")}),
        };
        let geometry = match chart_geometry(&field.complex.contact, &ids, 8) {
            Ok(geometry) => serde_json::json!({
                "status": "ok",
                "dimension": geometry.dimension,
                "projective_rank": geometry.projective_rank,
                "affine_dimension": geometry.affine_dimension,
                "metric_positive_definite": geometry.metric_positive_definite,
                "neighbor_distance_cv": geometry.neighbor_distance_cv
            }),
            Err(error) => serde_json::json!({"status": "refused", "error": format!("{error:?}")}),
        };
        let observed_channels = field
            .complex
            .p_sets
            .values
            .values()
            .flatten()
            .filter(|value| value.im.abs() > 1.0e-9)
            .count();
        let mut graph_hasher = Sha256::new();
        for entry in field.complex.contact.entries() {
            graph_hasher.update(entry.from.0.to_le_bytes());
            graph_hasher.update(entry.to.0.to_le_bytes());
            graph_hasher.update(entry.weight.re.to_le_bytes());
            graph_hasher.update(entry.weight.im.to_le_bytes());
        }
        let contact_graph_digest = format!("{:x}", graph_hasher.finalize())[..12].to_string();
        let mut pset_hasher = Sha256::new();
        for (region, values) in &field.complex.p_sets.values {
            pset_hasher.update(region.0.to_le_bytes());
            for value in values {
                pset_hasher.update(value.re.to_le_bytes());
                pset_hasher.update(value.im.to_le_bytes());
            }
        }
        let p_set_digest = format!("{:x}", pset_hasher.finalize())[..12].to_string();
        let unfolded = field.unfold_measured_geometry(0);
        let mut measured_unfolds = serde_json::Map::new();
        for start in 0..summary.regions as u16 {
            let reach = field.unfold_measured_geometry(start);
            if reach.reached_regions <= 1 && start != 0 {
                continue;
            }
            measured_unfolds.insert(
                start.to_string(),
                serde_json::json!({
                    "reached_regions": reach.reached_regions,
                    "total_regions": reach.total_regions,
                    "horizon_edges": reach.horizon_edges,
                    "cycle_edges": reach.cycle_edges,
                    "cycle_center_error_max": reach.cycle_center_error_max,
                    "cycle_yaw_error_max": reach.cycle_yaw_error_max,
                    "poses": reach.poses.iter().map(|(region, (center, yaw))| {
                        serde_json::json!({
                            "region": region,
                            "center": center,
                            "yaw": yaw
                        })
                    }).collect::<Vec<_>>()
                }),
            );
        }
        let atom_materials: std::collections::BTreeSet<u16> =
            seed.atoms.iter().map(|atom| atom.material).collect();
        let biome_materials: std::collections::BTreeSet<u16> = seed
            .biome
            .as_ref()
            .into_iter()
            .flat_map(|biome| biome.regions.iter())
            .flat_map(|region| region.materials)
            .collect();
        let overlap = atom_materials.intersection(&biome_materials).count();
        let mut nodes = std::collections::BTreeSet::new();
        for entry in field.complex.contact.entries() {
            nodes.insert((entry.from.0.min(entry.to.0), entry.from.0.max(entry.to.0)));
        }
        let measured_edges = field.measured_motors.len() / 2;
        let material_mean = if field.material_distance.is_empty() {
            0.0
        } else {
            field.material_distance.values().sum::<f32>() / field.material_distance.len() as f32
        };
        let material_max = field
            .material_distance
            .values()
            .copied()
            .fold(0.0f32, f32::max);
        let support: Vec<serde_json::Value> = field
            .observed_support
            .iter()
            .map(|support| {
                serde_json::json!({
                    "region": support.region,
                    "atoms": support.atoms,
                    "centroid": support.centroid,
                    "rms_radius": support.rms_radius,
                    "normal_agreement": support.normal_agreement,
                    "residual_mean": support.residual_mean
                })
            })
            .collect();
        worlds.insert(
            name.into(),
            serde_json::json!({
                "atom_material_count": atom_materials.len(),
                "biome_material_count": biome_materials.len(),
                "atom_biome_material_overlap": overlap,
                "material_map_entries": field.material_map.len(),
                "material_distance_mean": material_mean,
                "material_distance_max": material_max,
                "atoms_assigned": field.atoms_assigned,
                "atoms_ambiguous": field.atoms_ambiguous,
                "atoms_unassigned": field.atoms_unassigned,
                "observed_support": support,
                "contact_edges": nodes.len(),
                "measured_motor_edges": measured_edges,
                "contact_transform_coverage": if nodes.is_empty() { 0.0 } else { measured_edges as f64 / nodes.len() as f64 },
                "measured_unfold": {
                    "reached_regions": unfolded.reached_regions,
                    "total_regions": unfolded.total_regions,
                    "horizon_edges": unfolded.horizon_edges,
                    "cycle_edges": unfolded.cycle_edges,
                    "cycle_center_error_max": unfolded.cycle_center_error_max,
                    "cycle_yaw_error_max": unfolded.cycle_yaw_error_max,
                    "poses": unfolded.poses.len()
                },
                "measured_unfolds": measured_unfolds,
                "seed_atoms": seed.atoms.len(),
                "seed_materials": seed.materials.len(),
                "seed_motors": seed.motors.len(),
                "regions": summary.regions,
                "contacts": summary.contacts,
                "contact_matrix_entries": field.complex.contact.entries().len(),
                "max_degree": summary.max_degree,
                "locally_connected_8": summary.locally_connected,
                "observed_regions": summary.observed_regions,
                "inferred_regions": summary.inferred_regions,
                "channels": summary.channels,
                "contact_motors": summary.contact_motors,
                "imaginary_channel_entries": observed_channels,
                "contact_graph_digest": contact_graph_digest,
                "chart": chart,
                "geometry": geometry,
                "p_set_digest": p_set_digest
            }),
        );
    }
    let report = serde_json::json!({
        "schema": "rheo-contact-field-probe/1",
        "worlds": worlds
    });
    println!("{}", serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?);
    Ok(())
}
