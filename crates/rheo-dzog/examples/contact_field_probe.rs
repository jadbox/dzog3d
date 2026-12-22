#![recursion_limit = "512"]
//! Contact-field measurement probe: compile canonical Q2/Pac-Man seeds into one
//! p-set/contact field and report topology, channel and chart metrics.

use rheo_dzog::contact_field::compile_contact_field;
use rheo_dzog::implicate::ImplicateSeed;
use rheo_dzog::observed_world::MeasuredSupportFrame;
use rheo_dzog::provenance::Origin;
use rheo_holomovement::{RegionId, chart_geometry, local_chart};
use sha2::{Digest, Sha256};

fn main() -> Result<(), String> {
    let q2_path = std::env::var("E4K_Q2_SEED")
        .unwrap_or_else(|_| "/mnt/storage/opencode/e3t_rebuild/q2_clean3/seed.seed".into());
    let pac_path = std::env::var("E4K_PAC_SEED")
        .unwrap_or_else(|_| "/mnt/storage/opencode/e3t_rebuild/pacman_30/seed.seed".into());
    let mut worlds = serde_json::Map::new();
    for (name, path) in [
        ("q2_clean3", q2_path.as_str()),
        ("pacman_30", pac_path.as_str()),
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
        let support_frame_total: usize = field
            .support_frames
            .iter()
            .map(|frames| frames.iter().flatten().count())
            .sum();
        let support_frame_regions = field
            .support_frames
            .iter()
            .filter(|frames| frames.iter().any(Option::is_some))
            .count();
        let mut shell_atoms = 0usize;
        let mut shell_matched = 0usize;
        let mut shell_plane_sum = 0.0f64;
        let mut shell_plane_max = 0.0f64;
        let mut shell_angle_sum = 0.0f64;
        let mut shell_angle_max = 0.0f64;
        let mut shell_inside = 0usize;
        let mut atom_counts: std::collections::BTreeMap<u16, usize> =
            std::collections::BTreeMap::new();
        for atom in &seed.atoms {
            *atom_counts.entry(atom.material).or_default() += 1;
        }
        let material_correspondence: Vec<serde_json::Value> = atom_counts
            .iter()
            .map(|(atom_material, count)| {
                let source = seed.materials.get(*atom_material as usize);
                let mapped = field.material_map.get(atom_material).copied();
                let target = mapped.and_then(|index| seed.materials.get(index as usize));
                serde_json::json!({
                    "atom_material": atom_material,
                    "atoms": count,
                    "source_albedo": source.map(|m| m.albedo),
                    "source_form": source.map(|m| m.form),
                    "mapped_material": mapped,
                    "distance": field.material_distance.get(atom_material),
                    "target_albedo": target.map(|m| m.albedo),
                    "target_form": target.map(|m| m.form)
                })
            })
            .collect();
        let frame_materials: Vec<serde_json::Value> = {
            let mut seen = std::collections::BTreeSet::new();
            for frames in &field.support_frames {
                for frame in frames.iter().flatten() {
                    seen.insert(frame.material);
                }
            }
            seen.into_iter()
                .map(|material| {
                    let target = seed.materials.get(material as usize);
                    serde_json::json!({
                        "material": material,
                        "albedo": target.map(|m| m.albedo),
                        "form": target.map(|m| m.form)
                    })
                })
                .collect()
        };
        let mut shell_region_counts = vec![0usize; summary.regions];
        let mut geom_matched = 0usize;
        let mut geom_plane_sum = 0.0f64;
        let mut geom_angle_sum = 0.0f64;
        let mut geom_inside = 0usize;
        let mut geom_region_counts = vec![0usize; summary.regions];
        let mut atom_min = [f32::INFINITY; 3];
        let mut atom_max = [f32::NEG_INFINITY; 3];
        let mut atom_normal_abs = [0.0f64; 3];
        let mut atom_normal_count = 0usize;
        let mut atom_axis_counts = [0usize; 3];
        let mut atom_coords: [Vec<f32>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        for atom in &seed.atoms {
            for axis in 0..3 {
                atom_min[axis] = atom_min[axis].min(atom.position[axis]);
                atom_max[axis] = atom_max[axis].max(atom.position[axis]);
                atom_normal_abs[axis] += f64::from(atom.plane.normal[axis].abs());
                atom_coords[axis].push(atom.position[axis]);
            }
            if !atom.plane.is_free_space() {
                atom_normal_count += 1;
                let mut dominant = 0usize;
                for axis in 1..3 {
                    if atom.plane.normal[axis].abs() > atom.plane.normal[dominant].abs() {
                        dominant = axis;
                    }
                }
                atom_axis_counts[dominant] += 1;
            }
        }
        let atom_percentiles: Vec<serde_json::Value> = atom_coords
            .iter_mut()
            .map(|values| {
                values.sort_by(f32::total_cmp);
                let pick = |q: f32| -> f32 {
                    if values.is_empty() {
                        return 0.0;
                    }
                    let index = ((values.len() - 1) as f32 * q.clamp(0.0, 1.0)).round() as usize;
                    values[index]
                };
                serde_json::json!([
                    pick(0.0),
                    pick(0.01),
                    pick(0.05),
                    pick(0.25),
                    pick(0.5),
                    pick(0.75),
                    pick(0.95),
                    pick(0.99),
                    pick(1.0)
                ])
            })
            .collect();
        let frames_json: Vec<serde_json::Value> = field
            .support_frames
            .iter()
            .enumerate()
            .flat_map(|(region, frames)| {
                frames
                    .iter()
                    .enumerate()
                    .filter_map(move |(slot, frame)| {
                        frame.map(|frame| {
                            serde_json::json!({
                                "region": region,
                                "slot": slot,
                                "center": frame.center,
                                "normal": frame.normal,
                                "extent": frame.extent,
                                "material": frame.material
                            })
                        })
                    })
            })
            .collect();
        let mut frame_stats = Vec::new();
        for (region, frames) in field.support_frames.iter().enumerate() {
            for (slot, frame) in frames.iter().enumerate() {
                let Some(frame) = frame else {
                    continue;
                };
                let (mut atoms, mut dsum, mut asum, mut inside, mut near_plane, mut aligned) =
                    (0usize, 0.0f64, 0.0f64, 0usize, 0usize, 0usize);
                for atom in &seed.atoms {
                    if atom.provenance != Origin::Observed || atom.plane.is_free_space() {
                        continue;
                    }
                    let Some(&mapped) = field.material_map.get(&atom.material) else {
                        continue;
                    };
                    if mapped != frame.material {
                        continue;
                    }
                    atoms += 1;
                    let distance = frame.plane_distance(atom.position).abs();
                    let dot = (atom.plane.normal[0] * frame.normal[0]
                        + atom.plane.normal[1] * frame.normal[1]
                        + atom.plane.normal[2] * frame.normal[2])
                        .abs()
                        .clamp(0.0, 1.0);
                    let angle = dot.acos();
                    if distance <= 0.1 {
                        near_plane += 1;
                    }
                    if angle <= 0.3 {
                        aligned += 1;
                    }
                    let (tu, tv) = MeasuredSupportFrame::tangent_basis(frame.normal);
                    let local = [
                        atom.position[0] - frame.center[0],
                        atom.position[1] - frame.center[1],
                        atom.position[2] - frame.center[2],
                    ];
                    let u = local[0] * tu[0] + local[1] * tu[1] + local[2] * tu[2];
                    let v = local[0] * tv[0] + local[1] * tv[1] + local[2] * tv[2];
                    if u.abs() <= frame.extent[0] && v.abs() <= frame.extent[1] {
                        inside += 1;
                    }
                    dsum += f64::from(distance);
                    asum += f64::from(angle);
                }
                frame_stats.push(serde_json::json!({
                    "region": region,
                    "slot": slot,
                    "material": frame.material,
                    "atoms": atoms,
                    "distance_mean": if atoms == 0 { 0.0 } else { dsum / atoms as f64 },
                    "angle_mean": if atoms == 0 { 0.0 } else { asum / atoms as f64 },
                    "near_plane_0_1": near_plane,
                    "normal_aligned_0_3": aligned,
                    "inside": inside
                }));
            }
        }
        for atom in &seed.atoms {
            if atom.provenance != Origin::Observed || atom.plane.is_free_space() {
                continue;
            }
            shell_atoms += 1;
            let Some(&mapped) = field.material_map.get(&atom.material) else {
                continue;
            };
            let mut best: Option<(f32, usize, bool, f32, f32)> = None;
            for (region, frames) in field.support_frames.iter().enumerate() {
                for frame in frames.iter().flatten() {
                    if frame.material != mapped {
                        continue;
                    }
                    let distance = frame.plane_distance(atom.position).abs();
                    let dot = (atom.plane.normal[0] * frame.normal[0]
                        + atom.plane.normal[1] * frame.normal[1]
                        + atom.plane.normal[2] * frame.normal[2])
                        .abs()
                        .clamp(0.0, 1.0);
                    let angle = dot.acos();
                    let (tu, tv) = MeasuredSupportFrame::tangent_basis(frame.normal);
                    let local = [
                        atom.position[0] - frame.center[0],
                        atom.position[1] - frame.center[1],
                        atom.position[2] - frame.center[2],
                    ];
                    let u = local[0] * tu[0] + local[1] * tu[1] + local[2] * tu[2];
                    let v = local[0] * tv[0] + local[1] * tv[1] + local[2] * tv[2];
                    let inside = u.abs() <= frame.extent[0] && v.abs() <= frame.extent[1];
                    let score = distance + 0.25 * angle;
                    if best.is_none_or(|(best_score, ..)| score < best_score) {
                        best = Some((score, region, inside, distance, angle));
                    }
                }
            }
            if let Some((_, region, inside, distance, angle)) = best {
                shell_matched += 1;
                shell_plane_sum += f64::from(distance);
                shell_plane_max = shell_plane_max.max(f64::from(distance));
                shell_angle_sum += f64::from(angle);
                shell_angle_max = shell_angle_max.max(f64::from(angle));
                if inside {
                    shell_inside += 1;
                }
                shell_region_counts[region] += 1;
            }
            let mut best_geom: Option<(f32, usize, bool, f32, f32)> = None;
            for (region, frames) in field.support_frames.iter().enumerate() {
                for frame in frames.iter().flatten() {
                    let distance = frame.plane_distance(atom.position).abs();
                    let dot = (atom.plane.normal[0] * frame.normal[0]
                        + atom.plane.normal[1] * frame.normal[1]
                        + atom.plane.normal[2] * frame.normal[2])
                        .abs()
                        .clamp(0.0, 1.0);
                    let angle = dot.acos();
                    let (tu, tv) = MeasuredSupportFrame::tangent_basis(frame.normal);
                    let local = [
                        atom.position[0] - frame.center[0],
                        atom.position[1] - frame.center[1],
                        atom.position[2] - frame.center[2],
                    ];
                    let u = local[0] * tu[0] + local[1] * tu[1] + local[2] * tu[2];
                    let v = local[0] * tv[0] + local[1] * tv[1] + local[2] * tv[2];
                    let inside = u.abs() <= frame.extent[0] && v.abs() <= frame.extent[1];
                    let score = distance + 0.25 * angle;
                    if best_geom.is_none_or(|(best_score, ..)| score < best_score) {
                        best_geom = Some((score, region, inside, distance, angle));
                    }
                }
            }
            if let Some((_, region, inside, distance, angle)) = best_geom {
                geom_matched += 1;
                geom_plane_sum += f64::from(distance);
                geom_angle_sum += f64::from(angle);
                if inside {
                    geom_inside += 1;
                }
                geom_region_counts[region] += 1;
            }
        }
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
                "support_frame_total": support_frame_total,
                "support_frame_regions": support_frame_regions,
                "shell_atoms": shell_atoms,
                "shell_material_frame_matched": shell_matched,
                "shell_best_plane_distance_mean": if shell_matched == 0 { 0.0 } else { shell_plane_sum / shell_matched as f64 },
                "shell_best_plane_distance_max": shell_plane_max,
                "shell_best_normal_angle_mean": if shell_matched == 0 { 0.0 } else { shell_angle_sum / shell_matched as f64 },
                "shell_best_normal_angle_max": shell_angle_max,
                "shell_best_inside_share": if shell_matched == 0 { 0.0 } else { shell_inside as f64 / shell_matched as f64 },
                "shell_best_region_counts": shell_region_counts,
                "geom_best_atoms": geom_matched,
                "geom_best_plane_distance_mean": if geom_matched == 0 { 0.0 } else { geom_plane_sum / geom_matched as f64 },
                "geom_best_normal_angle_mean": if geom_matched == 0 { 0.0 } else { geom_angle_sum / geom_matched as f64 },
                "geom_best_inside_share": if geom_matched == 0 { 0.0 } else { geom_inside as f64 / geom_matched as f64 },
                "geom_best_region_counts": geom_region_counts,
                "atom_position_min": atom_min,
                "atom_position_max": atom_max,
                "atom_position_percentiles": atom_percentiles,
                "atom_normal_abs_mean": if atom_normal_count == 0 { [0.0; 3] } else {
                    [
                        (atom_normal_abs[0] / atom_normal_count as f64) as f32,
                        (atom_normal_abs[1] / atom_normal_count as f64) as f32,
                        (atom_normal_abs[2] / atom_normal_count as f64) as f32,
                    ]
                },
                "atom_normal_dominant_axis": atom_axis_counts,
                "support_frames": frames_json,
                "shell_alignment": {
                    "atoms": field.shell_alignment.atoms,
                    "matched": field.shell_alignment.matched,
                    "unmatched": field.shell_alignment.unmatched,
                    "material_matched": field.shell_alignment.material_matched,
                    "plane_distance_mean": field.shell_alignment.plane_distance_mean,
                    "plane_distance_max": field.shell_alignment.plane_distance_max,
                    "normal_angle_mean": field.shell_alignment.normal_angle_mean,
                    "normal_angle_max": field.shell_alignment.normal_angle_max,
                    "region_atoms": field.shell_alignment.region_atoms
                },
                "material_correspondence": material_correspondence,
                "frame_materials": frame_materials,
                "frame_stats": frame_stats,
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
        "seed_paths": {
            "q2_clean3": q2_path,
            "pacman_30": pac_path
        },
        "worlds": worlds
    });
    println!("{}", serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?);
    Ok(())
}
