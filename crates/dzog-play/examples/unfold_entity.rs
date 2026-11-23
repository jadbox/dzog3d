//! Holographically unfold a discovered video entity (or isolated reference
//! crop) into a procedural `CreatureSpec` (`BodyPlan` + colour roles) and a
//! visual observed-vs-unfolded preview PNG.
//!
//! Usage:
//!   unfold_entity --holo <report.json> [--id 0] [--out <spec.json>] [--preview <png>]
//!   unfold_entity --crop <image.png> [--item] [--out <spec.json>] [--preview <png>]

use std::path::PathBuf;

use dzog_play::body::project_plan;
use dzog_play::unfold::{
    HologramInput, UnfoldOptions, hologram_from_rgb_crop, solve_hologram, unfold_hologram,
};

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut holo_path: Option<PathBuf> = None;
    let mut crop_path: Option<PathBuf> = None;
    let mut out_path: Option<PathBuf> = None;
    let mut preview_path: Option<PathBuf> = None;
    let mut entity_id: Option<usize> = None;
    let mut is_item = false;
    let mut solve = false;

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
            "--item" => {
                is_item = true;
                i += 1;
            }
            "--solve" => {
                solve = true;
                i += 1;
            }
            other => return Err(format!("unknown option {other}")),
        }
    }

    let input = if let Some(path) = holo_path {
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
        let kind_str = entry.get("kind").and_then(|v| v.as_str()).unwrap_or("");
        let mut h: HologramInput =
            serde_json::from_value(entry.clone()).map_err(|e| format!("entity parse: {e}"))?;
        if kind_str == "item" || is_item {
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

    let options = UnfoldOptions::default();
    let result = if solve {
        let solved = solve_hologram(&input, options);
        println!(
            "solve: winner {:?} score {:.3} ({} candidates)",
            solved.winner,
            solved.score,
            solved.candidates.len()
        );
        for c in &solved.candidates {
            println!(
                "  {:?}: score {:.3} (IoU {:.3}, color MAE {:.3}, {} segs)",
                c.strategy, c.score, c.silhouette_iou, c.color_mae, c.segments
            );
        }
        solved.result
    } else {
        unfold_hologram(&input, options)
    };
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
        for y in 0..ph {
            let wy = (1.0 - (y as f32 + 0.5) / ph as f32) * world_h;
            for x in 0..pw {
                let wx = ((x as f32 + 0.5) / pw as f32 - 0.5) * world_w;
                let mut best_z = f32::NEG_INFINITY;
                let mut best_rgb = [28u8, 28, 34];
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
                canvas.put_pixel(pw + 12 + x, y, image::Rgb(best_rgb));
            }
        }
        canvas
            .save(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }

    Ok(())
}
