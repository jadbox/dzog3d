//! Motor chain probe: our own dense flow correspondences -> pair motors ->
//! gated groupoid chain, scored against COLMAP's evidence as the oracle.
//!
//! usage: motor_chain <workdir> [--chain N] [--width 960] [--views 3000]

use std::path::{Path, PathBuf};

use image::imageops::FilterType;
use rheo_solver::chain::{compose, Gate, Segment};
use rheo_solver::motor::{
    baseline_error, decompose, identity, quaternion_rotation, ransac, rotation_error, Mat3,
};
use rheo_track::flow::{flow_correspondences, Correspondence};

struct Oracle {
    rotation: Mat3,
    center: [f64; 3],
}

fn main() -> Result<(), String> {
    let mut work = PathBuf::new();
    let mut chain_len = 20usize;
    let mut width = 960usize;
    let mut max_points = 3000usize;
    let mut threshold_px = 1.5f64;
    let mut start = 0usize;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--chain" => chain_len = args.next().ok_or("--chain N")?.parse().map_err(|e| format!("{e}"))?,
            "--width" => width = args.next().ok_or("--width N")?.parse().map_err(|e| format!("{e}"))?,
            "--views" => max_points = args.next().ok_or("--views N")?.parse().map_err(|e| format!("{e}"))?,
            "--threshold" => threshold_px = args.next().ok_or("--threshold PX")?.parse().map_err(|e| format!("{e}"))?,
            "--start" => start = args.next().ok_or("--start N")?.parse().map_err(|e| format!("{e}"))?,
            other => work = PathBuf::from(other),
        }
    }
    if work.as_os_str().is_empty() {
        return Err("usage: motor_chain <workdir> [--chain N] [--width PX] [--views K]".into());
    }
    let text = std::fs::read_to_string(work.join("evidence.json"))
        .map_err(|error| format!("{}: {error}", work.display()))?;
    let value: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{e}"))?;
    let intrinsics = &value["intrinsics"];
    let fx = intrinsics["fx"].as_f64().ok_or("intrinsics.fx")?;
    let fy = intrinsics["fy"].as_f64().ok_or("intrinsics.fy")?;
    let cx = intrinsics["cx"].as_f64().unwrap_or(0.0);
    let cy = intrinsics["cy"].as_f64().unwrap_or(0.0);
    let full_width = intrinsics["width"].as_f64().ok_or("intrinsics.width")?;
    let scale = width as f64 / full_width;
    let (fx, fy, cx, cy) = (fx * scale, fy * scale, cx * scale, cy * scale);
    let cameras: Vec<(String, Oracle)> = value["cameras"]
        .as_array()
        .ok_or("cameras")?
        .iter()
        .filter_map(|camera| {
            let name = camera["name"].as_str()?.to_string();
            let quaternion: Vec<f64> = camera["quaternion"]
                .as_array()?
                .iter()
                .map(|v| v.as_f64().unwrap_or(0.0))
                .collect();
            let center: Vec<f64> = camera["center"]
                .as_array()?
                .iter()
                .map(|v| v.as_f64().unwrap_or(0.0))
                .collect();
            if quaternion.len() != 4 || center.len() != 3 {
                return None;
            }
            Some((
                name,
                Oracle {
                    rotation: quaternion_rotation([quaternion[0], quaternion[1], quaternion[2], quaternion[3]]),
                    center: [center[0], center[1], center[2]],
                },
            ))
        })
        .collect();
    if cameras.len() < 2 {
        return Err("evidence has fewer than two cameras".into());
    }
    let cameras: Vec<(String, Oracle)> = cameras.into_iter().skip(start).collect();
    let count = chain_len.min(cameras.len());
    println!(
        "motor chain: {} / {} cameras, working width {} (xf {:.1})",
        count,
        cameras.len(),
        width,
        fx
    );

    let mut frames: Vec<(String, Vec<u8>)> = Vec::new();
    let mut frame_size = (0usize, 0usize);
    for (name, _) in &cameras[..count] {
        let path = work.join("frames").join(name);
        let image = image::open(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let height = (image.height() as f64 * scale).round() as u32;
        let small = image.resize_exact(width as u32, height.max(2), FilterType::Triangle);
        let luma = small.to_luma8();
        frame_size = (luma.width() as usize, luma.height() as usize);
        frames.push((name.clone(), luma.into_raw()));
    }

    let gate = Gate { min_inliers: 120, min_ratio: 0.15 };
    let mut segments: Vec<Segment> = Vec::new();
    let mut segment = Segment {
        start: cameras[0].0.clone(),
        views: 1,
        cumulative_error_deg: 0.0,
    };
    let mut est_cum = identity();
    let mut oracle_cum = identity();
    let mut admitted = 0usize;
    let mut refused = 0usize;

    for index in 0..count - 1 {
        let (name_a, a) = &cameras[index];
        let (name_b, b) = &cameras[index + 1];
        let (w, h) = frame_size;
        let correspondences = flow_correspondences(&frames[index].1, &frames[index + 1].1, w, h);
        // Stratified by image cell: the motor is a relation over the whole
        // field, so the sample must cover it. Ranking globally by texture
        // strength elects the foliage and ignores the wall that is static.
        let cells_x = 12usize;
        let cells_y = 8usize;
        let per_cell = (max_points / (cells_x * cells_y)).max(8);
        let mut buckets: Vec<Vec<(Correspondence, f32)>> = vec![Vec::new(); cells_x * cells_y];
        for c in correspondences.iter().filter(|c| c.score > 1.0) {
            let cx_i = ((c.from[0] as usize) * cells_x / frame_size.0).min(cells_x - 1);
            let cy_i = ((c.from[1] as usize) * cells_y / frame_size.1).min(cells_y - 1);
            buckets[cy_i * cells_x + cx_i].push((*c, c.score));
        }
        let mut scored: Vec<(Correspondence, f32)> = Vec::new();
        for bucket in buckets.iter_mut() {
            bucket.sort_by(|x, y| y.1.total_cmp(&x.1));
            scored.extend(bucket.iter().take(per_cell).copied());
        }
        scored.sort_by(|x, y| y.1.total_cmp(&x.1));
        scored.truncate(max_points);
        let pa: Vec<[f64; 2]> = scored
            .iter()
            .map(|(c, _)| [((c.from[0] as f64) - cx) / fx, ((c.from[1] as f64) - cy) / fy])
            .collect();
        let pb: Vec<[f64; 2]> = scored
            .iter()
            .map(|(c, _)| [((c.to[0] as f64) - cx) / fx, ((c.to[1] as f64) - cy) / fy])
            .collect();

        // The oracle's own relative motor for this pair.
        let r_or = {
            let mut product = [[0.0f64; 3]; 3];
            for i in 0..3 {
                for j in 0..3 {
                    let mut sum = 0.0;
                    for k in 0..3 {
                        sum += b.rotation[i][k] * a.rotation[j][k];
                    }
                    product[i][j] = sum;
                }
            }
            product
        };
        let t_or = {
            let d = [
                a.center[0] - b.center[0],
                a.center[1] - b.center[1],
                a.center[2] - b.center[2],
            ];
            let mut out = [0.0f64; 3];
            for i in 0..3 {
                out[i] = b.rotation[i][0] * d[0] + b.rotation[i][1] * d[1] + b.rotation[i][2] * d[2];
            }
            out
        };
        oracle_cum = compose(r_or, oracle_cum);

        let threshold = threshold_px / fx;
        let result = ransac(&pa, &pb, threshold, 400);
        let estimate = if result.count >= 8 {
            decompose(result.essential, &pa, &pb).map(|(r, t)| {
                (
                    r,
                    t,
                    rotation_error(r, r_or),
                    baseline_error(t, t_or),
                )
            })
        } else {
            None
        };
        let admitted_here = match &estimate {
            Some((_, _, _, _)) => gate.admit(result.count, pa.len()),
            None => false,
        };
        if admitted_here {
            let (r, _, step, base) = estimate.as_ref().unwrap();
            est_cum = compose(*r, est_cum);
            segment.views += 1;
            segment.cumulative_error_deg = rotation_error(est_cum, oracle_cum);
            admitted += 1;
            println!(
                "  {name_a}->{name_b}: flow {}, inliers {} ({:.0}%), step {:.2} deg, baseline {:.2} deg, cumulative {:.2} deg",
                pa.len(),
                result.count,
                100.0 * result.count as f64 / pa.len().max(1) as f64,
                step,
                base,
                segment.cumulative_error_deg
            );
        } else {
            refused += 1;
            segments.push(segment);
            segment = Segment {
                start: name_b.clone(),
                views: 1,
                cumulative_error_deg: 0.0,
            };
            est_cum = identity();
            oracle_cum = identity();
            println!(
                "  {name_a}->{name_b}: REFUSED (inliers {}/{}, {:.0}%) -> new segment at {name_b}",
                result.count,
                pa.len(),
                100.0 * result.count as f64 / pa.len().max(1) as f64
            );
        }
    }
    segments.push(segment);
    println!(
        "admitted {admitted}, refused {refused}, segments {}",
        segments.len()
    );
    for seg in &segments {
        if seg.views > 1 {
            println!(
                "  segment {}: {} views, cumulative {:.2} deg",
                seg.start, seg.views, seg.cumulative_error_deg
            );
        }
    }
    let longest = segments.iter().map(|s| s.views).max().unwrap_or(1);
    let best_error = segments
        .iter()
        .filter(|s| s.views > 1)
        .map(|s| s.cumulative_error_deg)
        .fold(f64::INFINITY, f64::min);
    println!("gate: longest {longest} views, best cumulative {best_error:.2} deg");
    Ok(())
}
