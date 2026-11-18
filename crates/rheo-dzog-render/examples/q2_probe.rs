use rheo_dzog_render::q2::Q2Level;

fn main() -> Result<(), String> {
    let pak = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "/mnt/storage/opencode/q2demo/Install/Data/baseq2/pak0.pak".into());
    let map = std::env::args().nth(2).unwrap_or_else(|| "demo1".into());
    let level = Q2Level::load_pak(&pak, &map)?;
    let mut tris = 0usize;
    let mut lm = 0usize;
    let mut water = 0usize;
    let mut lm_samples = 0usize;
    let mut max_dim = [0usize; 2];
    for triangle in &level.triangles {
        tris += 1;
        if let Some(block) = triangle.lightmap {
            lm_samples += block.width * block.height;
            max_dim[0] = max_dim[0].max(block.width);
            max_dim[1] = max_dim[1].max(block.height);
        }
        lm += usize::from(triangle.lightmap.is_some());
        water += usize::from(level.materials[triangle.material as usize].watery);
    }
    println!(
        "q2 {}: {} triangles, {} materials, {} lightmapped, {} water, bounds {:?}..{:?}, entities {} B, lighting {} B, leafs {}",
        level.name,
        tris,
        level.materials.len(),
        lm,
        water,
        level.bounds_min,
        level.bounds_max,
        level.entities.len(),
        level.lighting.len(),
        level.leafs.len()
    );
    println!(
        "  lightmap samples {lm_samples} (lighting {} samples) max {max_dim:?}",
        level.lighting.len() / 3
    );
    let mut seen = std::collections::BTreeSet::new();
    let mut sizes: Vec<_> = level
        .triangles
        .iter()
        .filter_map(|t| {
            t.lightmap
                .and_then(|b| seen.insert(t.face).then_some(b.width * b.height))
        })
        .collect();
    sizes.sort_unstable();
    println!(
        "  blocks {} sum {} p50 {:?} p90 {:?} p99 {:?} max {:?}",
        sizes.len(),
        sizes.iter().sum::<usize>(),
        sizes[sizes.len() / 2],
        sizes[sizes.len() * 9 / 10],
        sizes[sizes.len() * 99 / 100],
        sizes.last()
    );
    let mut wmin = [f32::INFINITY; 3];
    let mut wmax = [f32::NEG_INFINITY; 3];
    for t in &level.triangles {
        if level.materials[t.material as usize].watery {
            for p in t.p {
                for a in 0..3 {
                    wmin[a] = wmin[a].min(p[a]);
                    wmax[a] = wmax[a].max(p[a]);
                }
            }
        }
    }
    println!("  water bounds {wmin:?}..{wmax:?}");
    if let Some(t) = level
        .triangles
        .iter()
        .find(|t| level.materials[t.material as usize].watery)
    {
        let c = [
            (t.p[0][0] + t.p[1][0] + t.p[2][0]) / 3.0,
            (t.p[0][1] + t.p[1][1] + t.p[2][1]) / 3.0,
            (t.p[0][2] + t.p[1][2] + t.p[2][2]) / 3.0,
        ];
        println!("  first water centroid {c:?} normal {:?}", t.normal);
        let mut smin = [f32::INFINITY; 3];
        let mut smax = [f32::NEG_INFINITY; 3];
        let mut sn = 0;
        for t in &level.triangles {
            if level.materials[t.material as usize].sky {
                sn += 1;
                for p in t.p {
                    for a in 0..3 {
                        smin[a] = smin[a].min(p[a]);
                        smax[a] = smax[a].max(p[a]);
                    }
                }
            }
        }
        println!("  sky tris {sn} bounds {smin:?}..{smax:?}");
    }
    for m in level.materials.iter().take(12) {
        println!(
            "  {:24} flags {:#06x} albedo {:?} water {} sky {}",
            m.texture, m.flags, m.albedo, m.watery, m.sky
        );
    }
    Ok(())
}
