//! Holographically unfold a discovered video entity (or isolated reference
//! crop) into a procedural `CreatureSpec` (`BodyPlan` + colour roles) and a
//! visual observed-vs-unfolded preview PNG.
//!
//! Usage:
//!   unfold_entity --holo <report.json> [--id 0] [--out <spec.json>] [--preview <png>]
//!   unfold_entity --crop <image.png> [--item] [--out <spec.json>] [--preview <png>]
//!   unfold_entity --holo <report.json> --strategy fractal --out <creature_spec.json>

use std::path::PathBuf;

use dzog_play::body::{CreatureSpec, project_plan};
use dzog_play::unfold::{
    HologramInput, UnfoldOptions, hologram_from_rgb_crop, load_depth_sidecar_png, solve_hologram,
    unfold_hologram,
};

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut holo_path: Option<PathBuf> = None;
    let mut crop_path: Option<PathBuf> = None;
    let mut depth_path: Option<PathBuf> = None;
    let mut out_path: Option<PathBuf> = None;
    let mut preview_path: Option<PathBuf> = None;
    let mut check_path: Option<PathBuf> = None;
    let mut entity_id: Option<usize> = None;
    let mut is_item = false;
    let mut solve = false;
    let mut strategy = None::<String>;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--holo" => {
                holo_path = Some(PathBuf::from(args.get(i + 1).ok_or("missing --holo")?));
                i += 2;
            }
            "--crop" => {
                crop_path = Some(PathBuf::from(args.get(i + 1).ok_or("missing --crop")?));
                i += 2;
            }
            "--depth" => {
                depth_path = Some(PathBuf::from(args.get(i + 1).ok_or("missing --depth")?));
                i += 2;
            }
            "--id" => {
                entity_id = Some(
                    args.get(i + 1)
                        .ok_or("missing --id")?
                        .parse()
                        .map_err(|_| "invalid --id")?,
                );
                i += 2;
            }
            "--out" => {
                out_path = Some(PathBuf::from(args.get(i + 1).ok_or("missing --out")?));
                i += 2;
            }
            "--preview" => {
                preview_path = Some(PathBuf::from(args.get(i + 1).ok_or("missing --preview")?));
                i += 2;
            }
            "--check" => {
                check_path = Some(PathBuf::from(args.get(i + 1).ok_or("missing --check")?));
                i += 2;
            }
            "--item" => {
                is_item = true;
                i += 1;
            }
            "--solve" => {
                solve = true;
                i += 1;
            }
            "--strategy" => {
                strategy = Some(args.get(i + 1).ok_or("missing --strategy")?.clone());
                i += 2;
            }
            other => return Err(format!("unknown option {other}")),
        }
    }

    let mut input = if let Some(path) = holo_path {
        let raw = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let val: serde_json::Value =
            serde_json::from_str(&raw).map_err(|e| format!("holo json: {e}"))?;
        let entities = val
            .get("entities")
            .and_then(|v| v.as_array())
            .ok_or("holo json missing entities array")?;
        let target_id = entity_id.unwrap_or(0);
        let entry = entities
            .iter()
            .find(|e| e.get("id").and_then(|v| v.as_u64()) == Some(target_id as u64))
            .or_else(|| entities.get(target_id))
            .ok_or_else(|| format!("entity id {target_id} not found"))?;
        // The motion kind (Creature/Item) is a motion label, not a shape. A
        // world-anchored guard is still a creature-sized body; scale/topology is
        // the caller's `--item` choice, and the motion form is read separately
        // by `evaluate mover`. Unfold consumes every body.
        let mut h: HologramInput =
            serde_json::from_value(entry.clone()).map_err(|e| format!("entity parse: {e}"))?;
        if is_item {
            h.is_item = true;
        }
        h
    } else if let Some(path) = crop_path {
        let img = image::open(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?
            .to_rgb8();
        hologram_from_rgb_crop(&img, 48, is_item)
    } else {
        return Err("provide --holo <report.json> or --crop <image.png>".into());
    };
    // Held-out check: score a fitted spec against a hologram the fit never saw.
    if let Some(path) = check_path {
        let want_spec = out_path.ok_or("--check needs --out <spec.json> from the fit run")?;
        let spec: CreatureSpec = serde_json::from_str(
            &std::fs::read_to_string(&want_spec).map_err(|e| format!("{}: {e}", want_spec.display()))?,
        )
        .map_err(|e| format!("spec parse: {e}"))?;
        let val: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?,
        )
        .map_err(|e| format!("check json: {e}"))?;
        let id = entity_id.unwrap_or(0);
        let entry = val
            .get("entities")
            .and_then(|v| v.as_array())
            .and_then(|list| {
                list.iter().find(|e| e.get("id").and_then(|v| v.as_u64()) == Some(id as u64))
            })
            .ok_or_else(|| format!("check hologram has no entity {id}"))?;
        let held: HologramInput =
            serde_json::from_value(entry.clone()).map_err(|e| format!("entity parse: {e}"))?;
        let (iou, edge_iou, color_mae) =
            dzog_play::unfold::score_spec(&held, &spec, UnfoldOptions::default());
        println!(
            "check: held-out id {id} silhouette IoU {iou:.3}, spatial {edge_iou:.3}, colour MAE {color_mae:.3}"
        );
        return Ok(());
    }
    if let Some(dpath) = depth_path {
        input.depth = Some(load_depth_sidecar_png(&dpath, input.grid_w, input.grid_h)?);
        input.depth_provenance = Some("inferred".into());
    }

    let options = UnfoldOptions::default();
    let mut result = if solve {
        let solved = solve_hologram(&input, options);
        println!(
            "solve: winner {:?} score {:.3} ({} candidates)",
            solved.winner,
            solved.score,
            solved.candidates.len()
        );
        for c in &solved.candidates {
            println!(
                "  {:?}: score {:.3} (IoU {:.3}, spatial {:.3}, colour MAE {:.3}, {} segs)",
                c.strategy, c.score, c.silhouette_iou, c.edge_iou, c.color_mae, c.segments
            );
        }
        solved.result
    } else {
        unfold_hologram(&input, options)
    };

    // Force one generative strategy for downstream engine testing.
    if let Some(name) = strategy.as_deref() {
        match name {
            "fractal" | "holon" => {
                let w = input.grid_w as usize;
                let h = input.grid_h as usize;
                let raw: Vec<bool> = input.mask.iter().map(|&v| v >= 0.40).collect();
                let symmetry = {
                    let mut inter = 0u32;
                    let mut uni = 0u32;
                    for y in 0..h {
                        for x in 0..w {
                            let a = raw[y * w + x];
                            let b = raw[y * w + (w - 1 - x)];
                            if a && b {
                                inter += 1;
                            }
                            if a || b {
                                uni += 1;
                            }
                        }
                    }
                    if uni == 0 { 1.0 } else { inter as f32 / uni as f32 }
                };
                let target: Vec<bool> = if symmetry >= 0.62 {
                    (0..w * h)
                        .map(|i| raw[i] || raw[(i / w) * w + (w - 1 - (i % w))])
                        .collect()
                } else {
                    raw
                };
                let aspect = input.aspect.clamp(0.45, 3.2);
                let base_h = if input.is_item { options.item_height_m } else { options.creature_height_m };
                let max_w = if input.is_item { 0.80 } else { 1.05 };
                let world_w = (base_h / aspect).min(max_w);
                let world_h = (world_w * aspect).min(base_h);
                let edt = vec![0.0f32; w * h];
                let depth = input.depth.as_deref().filter(|d| d.len() == w * h);
                let tree = dzog_play::holon_tree::HolonTree::unfold_from_hologram_with_depth(
                    &target, &input.rgb, depth, &edt, w, h, world_w, world_h, symmetry >= 0.62,
                );
                let (pm, _) = tree.project_orthographic_strided(w, h, world_w, world_h, 1);
                let inter = pm.iter().zip(&target).filter(|(a, b)| **a && **b).count() as f32;
                let uni = pm.iter().zip(&target).filter(|(a, b)| **a || **b).count() as f32;
                result.spec.holon_tree = Some(tree);
                result.silhouette_iou = if uni > 0.0 { inter / uni } else { 0.0 };
            }
            other => return Err(format!("unknown --strategy {other}")),
        }
    }
    println!(
        "unfold: segments {} (far LOD {}), silhouette IoU {:.3}, color MAE {:.3}, symmetry {:.3}, item={}",
        result.segments,
        result.far_lod_segments,
        result.silhouette_iou,
        result.color_mae,
        result.symmetry,
        input.is_item
    );

    if let Some(path) = out_path {
        let json = serde_json::to_string_pretty(&result.spec).map_err(|e| e.to_string())?;
        std::fs::write(&path, json).map_err(|e| format!("{}: {e}", path.display()))?;
    }

    if let Some(path) = preview_path {
        let scale = 4u32;
        let gw = input.grid_w;
        let gh = input.grid_h;
        let pw = gw * scale;
        let ph = gh * scale;
        let mut canvas = image::RgbImage::from_pixel(pw * 2 + 12, ph, image::Rgb([18, 18, 22]));

        // Left: observed consensus hologram (masked).
        for y in 0..gh {
            for x in 0..gw {
                let idx = (y * gw + x) as usize;
                let m = input.mask[idx];
                let c = input.rgb[idx];
                let px = if m >= 0.4 {
                    [
                        (c[0].clamp(0.0, 1.0) * 255.0) as u8,
                        (c[1].clamp(0.0, 1.0) * 255.0) as u8,
                        (c[2].clamp(0.0, 1.0) * 255.0) as u8,
                    ]
                } else {
                    [28, 28, 34]
                };
                for dy in 0..scale {
                    for dx in 0..scale {
                        canvas.put_pixel(x * scale + dx, y * scale + dy, image::Rgb(px));
                    }
                }
            }
        }

        // Right: unfolded procedural BodyPlan projected back to observer plane.
        let world_h = if input.is_item {
            options.item_height_m
        } else {
            options.creature_height_m
        };
        let world_w = world_h / input.aspect.clamp(0.45, 3.2);
        let capsules = project_plan(
            &result.spec.plan,
            [0.0; 3],
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            &result.spec,
            0.0,
        );
        // A fitted HolonTree is the better right-hand model when present: it is
        // the same field the engine meshes, so the preview cannot flatter it.
        let holon = result.spec.holon_tree.as_ref().map(|tree| {
            tree.project_orthographic_depth_strided(gw as usize, gh as usize, world_w, world_h, 1)
        });
        let holon = holon.filter(|(m, _, _)| m.iter().any(|&v| v));
        let (gwu, ghu) = (gw as usize, gh as usize);
        for y in 0..ph as usize {
            let wy = (1.0 - (y as f32 + 0.5) / ph as f32) * world_h;
            for x in 0..pw as usize {
                let wx = ((x as f32 + 0.5) / pw as f32 - 0.5) * world_w;
                let mut best_z = f32::NEG_INFINITY;
                let mut best_rgb = [28u8, 28, 34];
                if let Some((mask, rgb, depth)) = holon.as_ref() {
                    let gx = (x * gwu / pw as usize).min(gwu - 1);
                    let gy = (y * ghu / ph as usize).min(ghu - 1);
                    let gi = gy * gwu + gx;
                    if mask[gi] {
                        let col = rgb[gi];
                        let z = depth[gi];
                        if z >= best_z {
                            best_z = z;
                            let shade = 0.45 + 0.55 * z;
                            best_rgb = [
                                ((col[0] * shade).clamp(0.0, 1.0) * 255.0) as u8,
                                ((col[1] * shade).clamp(0.0, 1.0) * 255.0) as u8,
                                ((col[2] * shade).clamp(0.0, 1.0) * 255.0) as u8,
                            ];
                        }
                    }
                    canvas.put_pixel(pw + 12 + x as u32, y as u32, image::Rgb(best_rgb));
                    continue;
                }
                for cap in &capsules {
                    let ab = [cap.b[0] - cap.a[0], cap.b[1] - cap.a[1]];
                    let ap = [wx - cap.a[0], wy - cap.a[1]];
                    let len2 = ab[0] * ab[0] + ab[1] * ab[1];
                    let t = if len2 > 1.0e-8 {
                        ((ap[0] * ab[0] + ap[1] * ab[1]) / len2).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let cx = cap.a[0] + ab[0] * t;
                    let cy = cap.a[1] + ab[1] * t;
                    let d = (wx - cx).hypot(wy - cy);
                    if d <= cap.radius {
                        let nz = (1.0 - (d / cap.radius).powi(2)).max(0.0).sqrt();
                        let z = cap.a[2] + (cap.b[2] - cap.a[2]) * t + nz * cap.radius;
                        if z > best_z {
                            best_z = z;
                            let shade = 0.55 + 0.45 * nz;
                            let col = cap.material.albedo;
                            let glow = (cap.material.emission * 0.25).min(0.6);
                            best_rgb = [
                                ((col[0] * shade + glow).clamp(0.0, 1.0) * 255.0) as u8,
                                ((col[1] * shade + glow).clamp(0.0, 1.0) * 255.0) as u8,
                                ((col[2] * shade + glow).clamp(0.0, 1.0) * 255.0) as u8,
                            ];
                        }
                    }
                }
                canvas.put_pixel(pw + 12 + x as u32, y as u32, image::Rgb(best_rgb));
            }
        }
        canvas
            .save(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }

    Ok(())
}
