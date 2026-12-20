//! Combined observed gate: Quake 2 multi-room geometry + chunked SRTM terrain
//! in one support/BVH/page set, with dense/sparse GI parity and a no-black check.
//!
//! `cargo run -p rheo-dzog-render --profile fast --example combined_gate -- [pak] [hgt] [out.png]`

use rheo_dzog_render::level::{
    LevelAdapter, cut_opening, direct_gi_reference, merge_levels, one_bounce_gi_reference,
};
use rheo_dzog_render::q2::Q2Level;
use rheo_dzog_render::room::{RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene, Sky};
use rheo_dzog_render::terrain::TerrainLevel;

const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;

fn main() -> Result<(), String> {
    let pak = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "/mnt/storage/opencode/q2demo/Install/Data/baseq2/pak0.pak".into());
    let hgt = std::env::args()
        .nth(2)
        .unwrap_or_else(|| "/mnt/storage/opencode/terrain/N46E007.hgt".into());
    let out = std::env::args()
        .nth(3)
        .unwrap_or_else(|| "out/t3_34_combined_room_outdoor.png".into());
    let q2 = Q2Level::load_pak(&pak, "demo1")?;
    let q2 = cut_opening(q2, [1250.0, -400.0, -1800.0], [1500.0, 600.0, 800.0]);
    let bytes = std::fs::read(&hgt).map_err(|error| format!("read {hgt}: {error}"))?;
    let terrain = TerrainLevel::from_hgt_chunked(&bytes, "alps", 161, 12_000.0, 8)?;
    let chunk_count = terrain.chunks.len();
    let merged = merge_levels(q2, terrain.level, [-6050.0, -900.0, -8400.0], 0.15);
    let gi_dims: [usize; 3] = rheo_env::var("GI_DIMS")
        .ok()
        .and_then(|value| {
            let parts: Vec<usize> = value
                .split(',')
                .filter_map(|part| part.trim().parse().ok())
                .collect();
            (parts.len() == 3).then(|| [parts[0], parts[1], parts[2]])
        })
        .unwrap_or([64, 32, 64]);
    let mut adapter = if rheo_env::var("GATE_LOD").is_ok() {
        let coarse_terrain = TerrainLevel::from_hgt_chunked(&bytes, "alps", 81, 12_000.0, 8)?;
        let coarse = rheo_dzog_render::level::transform_level(
            coarse_terrain.level,
            [-6050.0, -900.0, -8400.0],
            0.15,
        );
        let adapter = LevelAdapter::new_with_lod_window(
            merged,
            Some(coarse),
            // Smaller pages put the far camera past the coarse threshold, so
            // the LOD parity check exercises coarse roots.
            1024.0,
            20,
            Some(([-400.0, -600.0, -2200.0], [2400.0, 900.0, 1400.0])),
            Some(gi_dims),
        )?;
        adapter.validate_page_geometry()?;
        adapter
    } else {
        LevelAdapter::new_with_lod_window(
            merged,
            None,
            1024.0,
            20,
            Some(([-400.0, -600.0, -2200.0], [2400.0, 900.0, 1400.0])),
            Some(gi_dims),
        )?
    };
    // `gi_albedo` is the observed diffuse form, not a fixture constant.
    let observed_albedo = {
        let mut weighted = 0.0f64;
        let mut area = 0.0f64;
        for triangle in &adapter.level.triangles {
            let material = &adapter.level.materials[triangle.material as usize];
            if material.sky || material.watery {
                continue;
            }
            let e1 = [
                triangle.p[1][0] - triangle.p[0][0],
                triangle.p[1][1] - triangle.p[0][1],
                triangle.p[1][2] - triangle.p[0][2],
            ];
            let e2 = [
                triangle.p[2][0] - triangle.p[0][0],
                triangle.p[2][1] - triangle.p[0][1],
                triangle.p[2][2] - triangle.p[0][2],
            ];
            let cross = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let tri_area = 0.5
                * (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt() as f64;
            let luma = (material.albedo[0] + material.albedo[1] + material.albedo[2]) as f64 / 3.0;
            weighted += tri_area * luma;
            area += tri_area;
        }
        if area > 0.0 {
            (weighted / area).clamp(0.05, 0.95) as f32
        } else {
            0.45
        }
    };
    let camera = [900.0, 32.0, 320.0];
    let yaw = (90.0f32).to_radians();
    let pitch = (0.0f32).to_radians();
    let forward = [
        yaw.sin() * pitch.cos(),
        pitch.sin(),
        yaw.cos() * pitch.cos(),
    ];
    for _ in 0..4 {
        adapter.update(camera, forward, 2500.0);
    }
    adapter.flush();
    let mut frame = adapter.prepare(camera);
    let observed = adapter.observed_geometry_pages(&frame);
    let observed_triangles = observed.triangles.len();
    let observed_nodes = observed.nodes.len();
    let observed_lightmaps = observed.lightmaps.len();
    let observed_bytes =
        observed_triangles * 128 + observed_nodes * 48 + observed_lightmaps * 128 * 128 * 4;
    // Q2 static emitters are baked into the observed lightmaps; re-evaluating
    // them as live lights would double count and force per-pixel shadow rays
    // for a frozen source. Only dynamic emitters are live.
    let mut lights: Vec<RoomLight> = Vec::new();
    lights.push(RoomLight {
        position: [camera[0], camera[1] + 32.0, camera[2]],
        color: [1.0, 0.94, 0.84],
        intensity: 30_000.0,
        radius: 8.0,
        direction: [0.0; 3],
        outer_cos: -1.0,
        inner_cos: -1.0,
        shadows: true,
        caustics: false,
        room: 0,
    });
    let scene = RoomScene {
        residual: None,
        observed: Some(observed),
        camera: RoomCamera {
            position: camera,
            yaw,
            pitch,
            fov_deg: 75.0,
        },
        room_min: adapter.gi_min,
        room_max: adapter.gi_max,
        lights,
        panels: Vec::new(),
        optics: None,
        scatter: None,
        local_scatter: None,
        field_charts: Vec::new(),
        options: RoomOptions {
            fxaa: false,
            gi_albedo: observed_albedo,
            gi_threshold: 0.004,
            ..RoomOptions::default()
        },
        spheres: Vec::new(),
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: Vec::new(),
        portals: Vec::new(),
        sky: Some(Sky {
            sun_direction: [0.35, 0.8, 0.4],
            sun_color: [1.0, 0.95, 0.86],
            sun_intensity: 5.0,
            horizon_color: [0.72, 0.82, 0.95],
            zenith_color: [0.18, 0.38, 0.72],
            ground_color: [0.22, 0.26, 0.20],
            haze: 0.0002,
            radiance_scale: 1.0,
        }),
        terrain: None,
        page_snapshot: None,
    };
    frame.field.set_lights(&scene.lights, camera);
    let (device, queue) = headless_device()?;
    let (dense_image, _dense_renderer) = render(
        &device,
        &queue,
        false,
        &scene,
        &frame.field,
        adapter.gi_dims,
        "out/t3_34_combined_room_outdoor.png",
    )?;
    let (sparse_image, mut sparse_renderer) = render(
        &device,
        &queue,
        true,
        &scene,
        &frame.field,
        adapter.gi_dims,
        "out/t3_34_combined_room_outdoor_sparse.png",
    )?;
    let gi_probe;
    // A static scene must not re-dispatch the sparse GI after its first
    // update: the per-brick dirty gate keeps the field resident.
    {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("combined_gate gi dirty probe"),
            size: wgpu::Extent3d {
                width: WIDTH,
                height: HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: sparse_renderer.format(),
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        sparse_renderer.update_with_frame(&queue, &scene, &frame.field)?;
        let report = sparse_renderer.render(&device, &queue, &view, WIDTH, HEIGHT, &scene)?;
        gi_probe = (
            report.gi_updates,
            report.gi_dirty_bricks,
            report.active_bricks,
        );
    }

    let direct_scene = RoomScene {
        residual: None,
        options: RoomOptions {
            gi_threshold: 1.0,
            ..scene.options.clone()
        },
        ..scene.clone()
    };
    // A reference readback measures the full-field operator: the sparse
    // cursor sees one sixteenth of the bricks per frame, so a single sparse
    // read is not a settled field. The sparse/dense parity above is the
    // budget evidence; the reference is the dense control.
    let (_, direct_renderer) = render(
        &device,
        &queue,
        false,
        &direct_scene,
        &frame.field,
        adapter.gi_dims,
        "out/t3_34_combined_room_outdoor_direct.png",
    )?;
    let readback = direct_renderer.read_gi(&device, &queue, adapter.gi_min, adapter.gi_max)?;
    let observed = scene.observed.as_ref().expect("observed geometry");
    let mut ref_sum = 0.0f64;
    let mut ref_max = 0.0f64;
    let mut ref_count = 0usize;
    let mut ref_skipped = 0usize;
    let mut ref_saturated = 0usize;
    let mut ref_mean = 0.0f64;
    let mut chroma_sum = 0.0f64;
    let mut grey_chroma = 0.0f64;
    let mut chroma_count = 0usize;
    let center = scene.camera.position;
    let dims = readback.dims;
    let extent = [
        adapter.gi_max[0] - adapter.gi_min[0],
        adapter.gi_max[1] - adapter.gi_min[1],
        adapter.gi_max[2] - adapter.gi_min[2],
    ];
    let cell = [
        extent[0] / dims[0] as f32,
        extent[1] / dims[1] as f32,
        extent[2] / dims[2] as f32,
    ];
    let lo = [
        (((center[0] - 360.0 - adapter.gi_min[0]) / extent[0]) * dims[0] as f32)
            .floor()
            .max(0.0) as usize,
        (((center[1] - 160.0 - adapter.gi_min[1]) / extent[1]) * dims[1] as f32)
            .floor()
            .max(0.0) as usize,
        (((center[2] - 360.0 - adapter.gi_min[2]) / extent[2]) * dims[2] as f32)
            .floor()
            .max(0.0) as usize,
    ];
    let hi = [
        ((((center[0] + 360.0 - adapter.gi_min[0]) / extent[0]) * dims[0] as f32).ceil() as usize)
            .min(dims[0]),
        ((((center[1] + 160.0 - adapter.gi_min[1]) / extent[1]) * dims[1] as f32).ceil() as usize)
            .min(dims[1]),
        ((((center[2] + 360.0 - adapter.gi_min[2]) / extent[2]) * dims[2] as f32).ceil() as usize)
            .min(dims[2]),
    ];
    for z in lo[2]..hi[2] {
        for y in lo[1]..hi[1] {
            for x in lo[0]..hi[0] {
                let p = [
                    adapter.gi_min[0] + (x as f32 + 0.5) * cell[0],
                    adapter.gi_min[1] + (y as f32 + 0.5) * cell[1],
                    adapter.gi_min[2] + (z as f32 + 0.5) * cell[2],
                ];
                let Some(field) = readback.probe([x as i32, y as i32, z as i32]) else {
                    ref_skipped += 1;
                    continue;
                };
                let reference = direct_gi_reference(&direct_scene, &adapter, observed, p);
                let field_luma = 0.2126 * field[0] + 0.7152 * field[1] + 0.0722 * field[2];
                let ref_luma =
                    0.2126 * reference[0] + 0.7152 * reference[1] + 0.0722 * reference[2];
                if ref_luma >= 15.0 {
                    // The GI encoding saturates at GI_SCALE; a cell lit above
                    // that is reported separately, not as transport error.
                    ref_saturated += 1;
                    continue;
                }
                let error = (field_luma - ref_luma).abs() as f64;
                ref_sum += error;
                ref_max = ref_max.max(error);
                ref_mean += ref_luma as f64;
                ref_count += 1;
                // Form, not magnitude: normalized channel ratios. A grey
                // runtime has 1:1:1 ratios and cannot match a coloured field.
                if field_luma > 0.05 && ref_luma > 0.05 {
                    for axis in 0..3 {
                        let reference_ratio = f64::from(reference[axis]) / f64::from(ref_luma);
                        chroma_sum += (f64::from(field[axis]) / f64::from(field_luma)
                            - reference_ratio)
                            .abs();
                        // What a neutral (1:1:1) runtime would score.
                        grey_chroma += (reference_ratio - 1.0).abs();
                    }
                    chroma_count += 3;
                }
            }
        }
    }
    let gi_ref = if ref_count > 0 {
        let mean = ref_sum / ref_count as f64;
        let reference_mean = ref_mean / ref_count as f64;
        Some((
            mean,
            ref_max,
            reference_mean,
            ref_count,
            ref_skipped,
            ref_saturated,
        ))
    } else {
        None
    };

    let bounce_scene = RoomScene {
        residual: None,
        options: RoomOptions {
            gi_threshold: rheo_env::var("BOUNCE_BOUNCES")
                .ok()
                .and_then(|v| v.parse().ok())
                .map(|v: f32| v)
                .unwrap_or(scene.options.gi_albedo.clamp(0.0, 0.999)),
            ..scene.options.clone()
        },
        ..scene.clone()
    };
    let (_, bounce_renderer) = render(
        &device,
        &queue,
        false,
        &bounce_scene,
        &frame.field,
        adapter.gi_dims,
        "out/t3_34_combined_room_outdoor_bounce.png",
    )?;
    let bounce_readback =
        bounce_renderer.read_gi(&device, &queue, adapter.gi_min, adapter.gi_max)?;
    if rheo_env::var("GI_BOUNCE_DEBUG").is_ok() {
        eprintln!("bounce passes {}", bounce_renderer.gi_bounces());
    }
    let observed = scene.observed.as_ref().expect("observed geometry");
    let camera = scene.camera.position;
    let mut points = Vec::new();
    for triangle in observed.triangles.iter() {
        let centroid = [
            (triangle.p0[0] + triangle.p1[0] + triangle.p2[0]) / 3.0,
            (triangle.p0[1] + triangle.p1[1] + triangle.p2[1]) / 3.0,
            (triangle.p0[2] + triangle.p1[2] + triangle.p2[2]) / 3.0,
        ];
        if (centroid[0] - camera[0]).abs() > 256.0
            || (centroid[1] - camera[1]).abs() > 64.0
            || (centroid[2] - camera[2]).abs() > 256.0
        {
            continue;
        }
        let length = (triangle.normal[0] * triangle.normal[0]
            + triangle.normal[1] * triangle.normal[1]
            + triangle.normal[2] * triangle.normal[2])
            .sqrt();
        if length < 0.5 {
            continue;
        }
        let mut normal = [
            triangle.normal[0] / length,
            triangle.normal[1] / length,
            triangle.normal[2] / length,
        ];
        if (0..3)
            .map(|axis| (camera[axis] - centroid[axis]) * normal[axis])
            .sum::<f32>()
            < 0.0
        {
            normal = [-normal[0], -normal[1], -normal[2]];
        }
        points.push((centroid, normal, triangle.albedo));
        if points.len() >= 96 {
            break;
        }
    }
    let mut pairs: Vec<(f64, f64)> = Vec::new();
    for (p, n, _albedo) in &points {
        // Compare at the field's own cell centre, not at the surface. The
        // direct term varies with distance to the headlamp, so a surface vs
        // cell-centre comparison is not a normalization test.
        let probe = [p[0] + n[0] * 2.0, p[1] + n[1] * 2.0, p[2] + n[2] * 2.0];
        let dims = bounce_readback.dims;
        let extent = [
            bounce_readback.room_max[0] - bounce_readback.room_min[0],
            bounce_readback.room_max[1] - bounce_readback.room_min[1],
            bounce_readback.room_max[2] - bounce_readback.room_min[2],
        ];
        let mut cell = [0i32; 3];
        let mut probe = probe;
        let mut free = false;
        for _ in 0..12 {
            for axis in 0..3 {
                cell[axis] = (((probe[axis] - bounce_readback.room_min[axis]) / extent[axis])
                    * dims[axis] as f32)
                    .floor() as i32;
            }
            if cell.iter().any(|value| *value < 0) {
                break;
            }
            if cell[0] as usize >= dims[0]
                || cell[1] as usize >= dims[1]
                || cell[2] as usize >= dims[2]
            {
                break;
            }
            let index =
                (cell[2] as usize * dims[1] + cell[1] as usize) * dims[0] + cell[0] as usize;
            if frame
                .field
                .support
                .get(index)
                .is_some_and(|value| *value != 0)
            {
                free = true;
                break;
            }
            probe = [
                probe[0] + n[0] * 8.0,
                probe[1] + n[1] * 8.0,
                probe[2] + n[2] * 8.0,
            ];
        }
        if !free {
            continue;
        }
        let Some(field) = bounce_readback.probe(cell) else {
            continue;
        };
        let center = [
            bounce_readback.room_min[0] + (cell[0] as f32 + 0.5) / dims[0] as f32 * extent[0],
            bounce_readback.room_min[1] + (cell[1] as f32 + 0.5) / dims[1] as f32 * extent[1],
            bounce_readback.room_min[2] + (cell[2] as f32 + 0.5) / dims[2] as f32 * extent[2],
        ];
        let field_luma = 0.2126 * field[0] + 0.7152 * field[1] + 0.0722 * field[2];
        let reference = one_bounce_gi_reference(&bounce_scene, &adapter, observed, center, *n, 24);
        let ref_luma = 0.2126 * reference[0] + 0.7152 * reference[1] + 0.0722 * reference[2];
        if ref_luma <= 1.0e-4 {
            continue;
        }
        pairs.push((field_luma as f64, ref_luma as f64));
    }
    let bounce_ref = if pairs.len() > 2 {
        let count = pairs.len() as f64;
        let sf: f64 = pairs.iter().map(|(f, _)| *f).sum();
        let sr: f64 = pairs.iter().map(|(_, r)| *r).sum();
        let sfr: f64 = pairs.iter().map(|(f, r)| *f * *r).sum();
        let srr: f64 = pairs.iter().map(|(_, r)| *r * *r).sum();
        let sff: f64 = pairs.iter().map(|(f, _)| *f * *f).sum();
        let raw: f64 = pairs.iter().map(|(f, r)| (f - r).abs()).sum();
        let scale = if srr > 0.0 { sfr / srr } else { 0.0 };
        let scaled: f64 = pairs.iter().map(|(f, r)| (f - scale * r).abs()).sum();
        let reference_mean = sr / count;
        let correlation = if sff > 0.0 && srr > 0.0 {
            sfr / (sff * srr).sqrt()
        } else {
            0.0
        };
        Some((
            scale,
            correlation,
            raw / count,
            reference_mean,
            pairs.len(),
            scaled / (count * (scale * reference_mean).max(1.0e-4)),
            sf / count,
        ))
    } else {
        None
    };

    let (mean, max, changed) = difference(&dense_image, &sparse_image);
    let (patch_mean, patch_max, patch_changed) =
        difference_region(&dense_image, &sparse_image, 320, 180, 320, 180);
    let caustic_error = (!adapter.caustics.is_empty()).then(|| {
        let mut total = 0.0f64;
        let mut worst = 0.0f32;
        let mut samples = 0usize;
        for chart in &adapter.caustics {
            let reference = chart.reference(chart.min[1] - 64.0, 256 * 256);
            let gain = (0.2126 * chart.sun_color[0]
                + 0.7152 * chart.sun_color[1]
                + 0.0722 * chart.sun_color[2])
                * rheo_dzog_render::caustic::SUN_CAUSTIC_GAIN;
            for (actual, expected) in chart.caustic.iter().zip(reference.iter()) {
                let luma = 0.2126 * actual[0] + 0.7152 * actual[1] + 0.0722 * actual[2];
                // The forward splat collapses to a delta on a degenerate chart;
                // the analytic relation is capped at 8, so the reference is too.
                let error = (luma / gain.max(1.0e-6) - expected.min(8.0)).abs();
                total += f64::from(error);
                worst = worst.max(error);
                samples += 1;
            }
        }
        let mean = if samples > 0 {
            total / samples as f64
        } else {
            0.0
        };
        (mean, worst)
    });

    // Rendered rebase parity: the frame origin and page keys move together,
    // world geometry and camera do not. The image must not pop.
    let rebase_parity = {
        adapter.rebase_pages([4, -2, 3]);
        for _ in 0..4 {
            adapter.update(camera, forward, 2500.0);
        }
        adapter.flush();
        let rebased_frame = adapter.prepare(camera);
        let rebased_observed = adapter.observed_geometry_pages(&rebased_frame);
        let rebased_scene = RoomScene {
            residual: None,
            observed: Some(rebased_observed),
            ..scene.clone()
        };
        let (rebased_image, _) = render(
            &device,
            &queue,
            false,
            &rebased_scene,
            &rebased_frame.field,
            adapter.gi_dims,
            "out/t3_34_combined_room_outdoor_rebased.png",
        )?;
        let (mean, max, changed) = difference(&dense_image, &rebased_image);
        (mean, max, changed)
    };

    let darkness = dense_image
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[0].max(pixel[1]).max(pixel[2]) < 8)
        .count() as f64
        / (WIDTH * HEIGHT) as f64;
    println!(
        "combined_gate: tri {tri} surfels {surf} chunks {chunks} observed {obs} nodes {nodes} lm {lm} bytes {bytes} pages {res}/{pend}/{stale} bricks {active}/{total} probes_dropped {dropped} support {support} sparse_parity mean {mean:.4} max {max} >6 {changed} patch mean {patch_mean:.4} max {patch_max} >6 {patch_changed} dark {darkness:.4} caustic {caustic} gi_ref {gi_ref} gi_chroma {gi_chroma} gi_bounce {gi_bounce} albedo {albedo:.3} rebase_mean {rebase_mean:.4} rebase_max {rebase_max} rebase_px {rebase_px} gi_updates {gi_updates} gi_dirty {gi_dirty} png {out}",
        tri = adapter.level.triangles.len(),
        surf = adapter.surfels.len(),
        chunks = chunk_count,
        obs = observed_triangles,
        nodes = observed_nodes,
        lm = observed_lightmaps,
        bytes = observed_bytes,
        res = frame.field.resident_pages,
        pend = frame.field.pending_pages,
        stale = frame.field.stale_pages,
        active = frame.field.active.bricks.len(),
        total = frame.field.brick_stats.total_bricks,
        dropped = frame.field.brick_stats.dropped_bricks,
        support = format!("{:?}", adapter.support_counts),
        gi_chroma = if chroma_count > 0 {
            format!(
                "{:.4}/grey {:.4}",
                chroma_sum / chroma_count as f64,
                grey_chroma / chroma_count as f64
            )
        } else {
            "none".into()
        },
        caustic = caustic_error
            .map(|(mean, max)| format!("mean {mean:.4} max {max:.4}"))
            .unwrap_or_else(|| "none".into()),
        gi_ref = gi_ref
            .map(|(mean, max, reference, count, skipped, saturated)| {
                format!(
                    "mean {mean:.4} max {max:.4} ref_mean {reference:.4} n {count} skipped {skipped} saturated {saturated}"
                )
            })
            .unwrap_or_else(|| "none".into()),
        gi_bounce = bounce_ref
            .map(|(scale, correlation, raw, reference, count, scaled, field)| {
                format!(
                    "scale {scale:.3} corr {correlation:.3} raw_mean {raw:.4} ref_mean {reference:.4} field_mean {field:.4} scaled_rel {scaled:.3} n {count}"
                )
            })
            .unwrap_or_else(|| "none".into()),
        albedo = observed_albedo,
        rebase_mean = rebase_parity.0,
        rebase_max = rebase_parity.1,
        rebase_px = rebase_parity.2,
        gi_updates = gi_probe.0,
        gi_dirty = format!("{}/{}", gi_probe.1, gi_probe.2),
        out = out
    );
    if darkness > 0.35 {
        return Err(format!(
            "combined scene has {darkness:.2} near-black pixels"
        ));
    }
    if rebase_parity.0 > 1.0 || rebase_parity.1 > 64 {
        return Err(format!(
            "rebase parity mean {:.4} max {} outside tolerance",
            rebase_parity.0, rebase_parity.1
        ));
    }
    if let Some((scale, correlation, _, _, _, scaled, _)) = bounce_ref {
        if !(0.75..=1.30).contains(&scale) || correlation < 0.95 || scaled > 0.30 {
            return Err(format!(
                "one-bounce reference scale {scale:.3} corr {correlation:.3} scaled {scaled:.3} outside the declared band"
            ));
        }
    }
    if let Some((mean, max, reference, _, _, _)) = gi_ref {
        if mean > 0.15 * reference.max(1.0e-4) || max > 2.5 {
            return Err(format!(
                "direct GI reference error mean {mean:.4} max {max:.4} outside the declared band"
            ));
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn render(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    sparse: bool,
    scene: &RoomScene,
    frame: &rheo_dzog_render::field_scene::PreparedFrame,
    gi_dims: [usize; 3],
    path: &str,
) -> Result<(Vec<u8>, RoomRenderer), String> {
    let mut renderer = if sparse {
        RoomRenderer::new_sparse(
            device,
            queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            gi_dims,
            [4, 4, 4],
            [8, 8, 8],
            [4, 4, 4],
        )?
    } else {
        RoomRenderer::new(
            device,
            queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            gi_dims,
            [4, 4, 4],
            [8, 8, 8],
            [4, 4, 4],
        )?
    };
    renderer.set_gi_period(1);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("combined_gate output"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: renderer.format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    renderer.update_with_frame(queue, scene, frame)?;
    let _report = renderer.render(device, queue, &view, WIDTH, HEIGHT, scene)?;
    let rgba = read_rgba(device, queue, &texture)?;
    std::fs::create_dir_all("out").map_err(|error| format!("out: {error}"))?;
    image::save_buffer(path, &rgba, WIDTH, HEIGHT, image::ColorType::Rgba8)
        .map_err(|error| format!("png: {error}"))?;
    Ok((rgba, renderer))
}

fn difference_region(
    a: &[u8],
    b: &[u8],
    x0: usize,
    y0: usize,
    width: usize,
    height: usize,
) -> (f64, u32, usize) {
    let mut sum = 0u64;
    let mut max = 0u32;
    let mut changed = 0usize;
    for y in y0..y0 + height {
        for x in x0..x0 + width {
            let index = (y * WIDTH as usize + x) * 4;
            let mut pixel = false;
            for channel in 0..3 {
                let diff = a[index + channel].abs_diff(b[index + channel]) as u32;
                sum += u64::from(diff);
                max = max.max(diff);
                pixel |= diff > 6;
            }
            changed += usize::from(pixel);
        }
    }
    (sum as f64 / (width * height * 3) as f64, max, changed)
}

fn difference(a: &[u8], b: &[u8]) -> (f64, u32, usize) {
    let mut sum = 0u64;
    let mut max = 0u32;
    let mut changed = 0usize;
    for (left, right) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0.iter()) {
        let mut pixel = false;
        for channel in 0..3 {
            let diff = left[channel].abs_diff(right[channel]) as u32;
            sum += u64::from(diff);
            max = max.max(diff);
            pixel |= diff > 6;
        }
        changed += usize::from(pixel);
    }
    (sum as f64 / (WIDTH * HEIGHT * 3) as f64, max, changed)
}

fn headless_device() -> Result<(wgpu::Device, wgpu::Queue), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .map_err(|error| format!("no GPU adapter: {error}"))?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("combined_gate"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}

fn read_rgba(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
) -> Result<Vec<u8>, String> {
    let padded = (WIDTH * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("combined_gate readback"),
        size: u64::from(padded * HEIGHT),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("combined_gate copy"),
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(HEIGHT),
            },
        },
        wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));
    let slice = readback.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll failed: {error}"))?;
    let mapped = slice
        .get_mapped_range()
        .map_err(|error| format!("GPU map failed: {error}"))?;
    let mut rgba = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
    for row in 0..HEIGHT as usize {
        let start = row * padded as usize;
        rgba.extend_from_slice(&mapped[start..start + (WIDTH * 4) as usize]);
    }
    drop(mapped);
    readback.unmap();
    Ok(rgba)
}
