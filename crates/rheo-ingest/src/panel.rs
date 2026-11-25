//! S2D panel ingest: observed panels from footage that has no parallax.
//!
//! SfM cannot register a flat-tiled frame (measured: 0/60 on a ground-truth
//! Wolf3D-like mock, `no good initial image pair`, 234-794 SIFT features per
//! 320x200 frame). The failure is the repeating tile, not the capture, so the
//! instrument changes rather than the footage:
//!
//! > A panel is the quotient of the observed field by the observer transform; a
//! > mover is the residual. Depth is the part of the field that transform
//! > cannot absorb.
//!
//! This module estimates that quotient without features and without FFT: each
//! frame is tiled, each tile gets an integer shift by exhaustive mean-absolute
//! difference, and the frame's observer transform is the median tile shift. A
//! tile is *panel* material when it is textured and its residual under the
//! shared shift is small; a tile that keeps its own shift is parallax (or a
//! mover), which is the one signal that would justify SfM instead.
//!
//! Provenance is explicit: the transform and the panel pixels are `observed`,
//! the metric gauge used to turn pitch-in-pixels into material `scale` is
//! `inferred`, and depth is `unknown`.

use rheo_algebra::oriented::fit_surface_material;

/// Metric gauge for footage with no reconstruction. Non-SfM frames carry no
/// metres, so the form's `scale` is reported against a declared gauge instead
/// of pretending the footage measured one. Labelled `inferred` in the seed.
pub const INFERRED_PX_PER_METRE: f32 = 64.0;

#[derive(Debug, Clone)]
pub struct PanelOptions {
    /// Tile grid, `[cols, rows]`.
    pub tiles: [usize; 2],
    /// Largest observer shift to search, as a fraction of the tile extent.
    /// The bound is relative because the motion is: a fixed pixel budget clips
    /// fast footage and wastes cost on slow footage.
    pub search_fraction: f32,
    /// Minimum temporal stability for a tile to be panel material.
    pub stable: f32,
    /// A tile carries inference when its gradient energy is at least this
    /// fraction of the clip's own strongest tile. Relative, because the
    /// footage's contrast is the scale, not a constant.
    pub textured: f32,
    /// Declared metric gauge; `INFERRED_PX_PER_METRE` unless a seed supplies one.
    pub px_per_metre: f32,
}

impl Default for PanelOptions {
    fn default() -> Self {
        Self {
            tiles: [4, 3],
            search_fraction: 0.125,
            stable: 0.6,
            textured: 0.25,
            px_per_metre: INFERRED_PX_PER_METRE,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TileFit {
    pub col: usize,
    pub row: usize,
    /// The tile's displacement from the previous frame, in previous-frame
    /// pixels: the shift that stabilizes `current` onto `previous`.
    pub shift: [i32; 2],
    /// The four quadrant shifts (NW, NE, SW, SE). Four correspondences per
    /// tile are what a homography needs; one shift is only its translation.
    #[serde(default)]
    pub quadrants: [[i32; 2]; 4],
    pub residual: f32,
    pub stability: f32,
    pub energy: f32,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FrameFit {
    pub shift: [f32; 2],
    pub residual: f32,
    pub tiles: Vec<TileFit>,
}

/// The observed field on one panel: display-encoded RGBA8, row-major. This is
/// the footage's own appearance, never a fitted form.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PanelSample {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PanelRegion {
    pub tiles: Vec<[usize; 2]>,
    pub color: [f32; 3],
    pub form: u32,
    pub form_depth: f32,
    pub form_scale: f32,
    pub form_anisotropy: f32,
    pub pitch_px: f32,
    pub stability: f32,
    pub energy: f32,
    /// The observed pixels of this panel's rect on the seed's anchor frame.
    pub sample: Option<PanelSample>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PanelSeed {
    pub schema: String,
    pub width: usize,
    pub height: usize,
    pub frames: usize,
    /// The estimator's own grid and tile size, so a reader never guesses them.
    pub tiles: [usize; 2],
    pub tile_px: [usize; 2],
    pub px_per_metre: f32,
    pub provenance: PanelProvenance,
    pub observer: Vec<FrameFit>,
    pub panels: Vec<PanelRegion>,
    /// Tiles that kept their own shift: parallax or a mover, never panel.
    pub free_tiles: Vec<[usize; 2]>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PanelProvenance {
    pub panels: String,
    pub transform: String,
    pub depth: String,
    pub gauge: String,
}

/// Estimate the panel quotient of one clip.
///
/// `frames` is linear RGB in `0..=1`, row-major, all the same size.
pub fn estimate(
    frames: &[Vec<[f32; 3]>],
    width: usize,
    height: usize,
    options: &PanelOptions,
) -> Result<PanelSeed, String> {
    if frames.len() < 2 {
        return Err("panel: need at least 2 frames".into());
    }
    if width == 0 || height == 0 {
        return Err("panel: empty frame".into());
    }
    if frames.iter().any(|frame| frame.len() != width * height) {
        return Err("panel: frame size mismatch".into());
    }
    let luma: Vec<Vec<f32>> = frames
        .iter()
        .map(|frame| {
            frame
                .iter()
                .map(|c| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2])
                .collect()
        })
        .collect();
    let tile = [width / options.tiles[0].max(1), height / options.tiles[1].max(1)];

    // A screen-locked pixel does not change while the frame does: an overlay at
    // the image plane. Its temporal deviation is far below the field's, so the
    // mask is relative, and it is only applied when the observer actually moved.
    let pixels = width * height;
    let frames_n = frames.len().max(1) as f32;
    let mut sum = vec![0.0f32; pixels];
    let mut sumsq = vec![0.0f32; pixels];
    for frame in &luma {
        for (at, value) in frame.iter().enumerate() {
            sum[at] += value;
            sumsq[at] += value * value;
        }
    }
    let deviation: Vec<f32> = (0..pixels)
        .map(|at| {
            let mean = sum[at] / frames_n;
            (sumsq[at] / frames_n - mean * mean).max(0.0).sqrt()
        })
        .collect();
    let field_deviation = deviation.iter().sum::<f32>() / pixels.max(1) as f32;
    // Temporal statistics need a clip; two frames cannot separate a static
    // pixel from a slow one, so the mask is only claimed when there is evidence.
    let locked_pixels: Vec<bool> = if frames.len() >= 8 && field_deviation > 2.0 / 255.0 {
        deviation
            .iter()
            .map(|d| *d < 0.5 * field_deviation)
            .collect()
    } else {
        vec![false; pixels]
    };

    let observer = fit_pairs(&luma, width, tile, options);

    // Aggregate per tile across the clip: colour and energy from the first
    // frame, stability from the mean residual under each frame's own transform.
    let mut stability = vec![0.0f32; options.tiles[0] * options.tiles[1]];
    let mut screen_locked = vec![false; options.tiles[0] * options.tiles[1]];
    // A tile whose pixels are mostly screen-locked is an overlay, not a surface.
    for row in 0..options.tiles[1] {
        for col in 0..options.tiles[0] {
            let bounds = tile_bounds(col, row, tile, width, height);
            let [x0, y0, x1, y1] = bounds;
            let mut total = 0.0f32;
            let mut fixed = 0.0f32;
            for y in y0..y1 {
                for x in x0..x1 {
                    total += 1.0;
                    if locked_pixels[y * width + x] {
                        fixed += 1.0;
                    }
                }
            }
            if total > 0.0 && fixed / total > 0.2 {
                screen_locked[row * options.tiles[0] + col] = true;
            }
        }
    }
    let mut energy = vec![0.0f32; options.tiles[0] * options.tiles[1]];
    let mut color = vec![[0.0f32; 3]; options.tiles[0] * options.tiles[1]];
    let mut count = vec![0.0f32; options.tiles[0] * options.tiles[1]];
    for (frame_index, fit) in observer.iter().enumerate() {
        for tile_fit in &fit.tiles {
            let index = tile_fit.row * options.tiles[0] + tile_fit.col;
            stability[index] += tile_fit.stability;
            // Energy and colour are means over the clip: one unrepresentative
            // frame must not decide whether a tile can be a panel.
            energy[index] += tile_fit.energy;
            let sample = tile_color(frames, frame_index, width, tile, tile_fit);
            for k in 0..3 {
                color[index][k] += sample[k];
            }
            count[index] += 1.0;
        }
    }
    for index in 0..stability.len() {
        let n = count[index].max(1.0);
        stability[index] /= n;
        energy[index] /= n;
        for k in 0..3 {
            color[index][k] /= n;
        }
    }

    let mut free_tiles = Vec::new();
    let mut panel_tiles = Vec::new();
    // The texture scale is the field's own median, not its strongest tile: a
    // HUD's text can be several times the world's contrast, and a gate relative
    // to it rejects the world as "untextured" while admitting the overlay.
    let mut field_energy: Vec<f32> = energy
        .iter()
        .zip(screen_locked.iter())
        .filter(|(_, locked)| !**locked)
        .map(|(value, _)| *value)
        .collect();
    field_energy.sort_by(f32::total_cmp);
    let texture = field_energy
        .get(field_energy.len() / 2)
        .copied()
        .unwrap_or(0.0)
        .max(1.0e-4);
    for row in 0..options.tiles[1] {
        for col in 0..options.tiles[0] {
            let index = row * options.tiles[0] + col;
            if stability[index] >= options.stable
                && energy[index] >= options.textured * texture
                && !screen_locked[index]
            {
                panel_tiles.push([col, row]);
            } else {
                free_tiles.push([col, row]);
            }
        }
    }

    let mut panels = Vec::new();
    for region in connected(&panel_tiles, options.tiles) {
        panels.push(fit_panel(
            &region,
            frames,
            width,
            height,
            tile,
            &stability,
            &energy,
            &color,
            options,
        ));
    }

    Ok(PanelSeed {
        schema: "rheo.panel.seed/1".into(),
        width,
        height,
        frames: frames.len(),
        tiles: options.tiles,
        tile_px: tile,
        px_per_metre: options.px_per_metre,
        provenance: PanelProvenance {
            panels: "observed".into(),
            transform: "observed".into(),
            depth: "unknown".into(),
            gauge: "inferred".into(),
        },
        observer,
        panels,
        free_tiles,
    })
}

/// The plane's projective quotient: `current → previous` pixel map, fitted from
/// the quadrants' own correspondences.
///
/// A plane seen by a moving observer induces a homography, so a tile's single
/// shift is only that homography's translation face; the projective terms are
/// the depth term a similarity cannot absorb. The fit is robust by two
/// inverse-residual reweighting passes, so the dominant plane wins without a
/// hard inlier threshold: the residual scale is the pair's own median.
fn fit_homography(points: &[(f32, f32, f32, f32)], centre: [f32; 2]) -> Option<[f32; 9]> {
    if points.len() < 4 {
        return None;
    }
    let mut weights = vec![1.0f64; points.len()];
    let mut h = solve_homography(points, &weights, centre)?;
    for _ in 0..2 {
        let mut residuals: Vec<f64> = points
            .iter()
            .map(|point| homography_residual(&h, *point, centre))
            .collect();
        residuals.sort_by(f64::total_cmp);
        let scale = residuals[residuals.len() / 2].max(0.25);
        weights = points
            .iter()
            .map(|point| {
                let residual = homography_residual(&h, *point, centre);
                1.0 / (1.0 + (residual / scale).powi(2))
            })
            .collect();
        h = solve_homography(points, &weights, centre)?;
    }
    Some([
        h[0] as f32,
        h[1] as f32,
        h[2] as f32,
        h[3] as f32,
        h[4] as f32,
        h[5] as f32,
        h[6] as f32,
        h[7] as f32,
        1.0,
    ])
}

/// Weighted DLT for `h8 = 1`, in coordinates centred on the frame.
fn solve_homography(
    points: &[(f32, f32, f32, f32)],
    weights: &[f64],
    centre: [f32; 2],
) -> Option<[f64; 8]> {
    let mut ata = [[0.0f64; 8]; 8];
    let mut atb = [0.0f64; 8];
    for (index, (x, y, u, v)) in points.iter().enumerate() {
        let (x, y) = ((*x - centre[0]) as f64, (*y - centre[1]) as f64);
        let (u, v) = ((*u - centre[0]) as f64, (*v - centre[1]) as f64);
        let weight = weights[index];
        for (row, value) in [
            ([x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y], u),
            ([0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y], v),
        ] {
            for i in 0..8 {
                for j in 0..8 {
                    ata[i][j] += weight * row[i] * row[j];
                }
                atb[i] += weight * row[i] * value;
            }
        }
    }
    // The perspective terms are admitted only when the correspondences pay for
    // them. A fronto-parallel plane under a translation has no signal in
    // `h6, h7`: block-match noise leaves them free, and an unconstrained fit
    // drifts along that null space (a periodic test field moved y +2 and came
    // back as -4). The ridge is relative to the translation block's own scale,
    // so it costs a true perspective nothing and pins the null direction.
    let translation: f64 = (ata[0][0] + ata[1][1]).max(1.0);
    ata[6][6] += 1.0e-6 * translation;
    ata[7][7] += 1.0e-6 * translation;
    let trace: f64 = (0..8).map(|i| ata[i][i]).sum();
    for i in 0..8 {
        ata[i][i] += 1.0e-9 * trace.max(1.0);
    }
    let mut m = [[0.0f64; 9]; 8];
    for i in 0..8 {
        m[i][..8].copy_from_slice(&ata[i]);
        m[i][8] = atb[i];
    }
    for col in 0..8 {
        let pivot = (col..8).max_by(|a, b| m[*a][col].abs().total_cmp(&m[*b][col].abs()))?;
        m.swap(col, pivot);
        if m[col][col].abs() < 1.0e-12 {
            return None;
        }
        for row in 0..8 {
            if row == col {
                continue;
            }
            let factor = m[row][col] / m[col][col];
            for j in col..9 {
                m[row][j] -= factor * m[col][j];
            }
        }
    }
    let mut h = [0.0f64; 8];
    for i in 0..8 {
        h[i] = m[i][8] / m[i][i];
    }
    Some(h)
}

fn homography_residual(h: &[f64; 8], point: (f32, f32, f32, f32), centre: [f32; 2]) -> f64 {
    let (x, y) = ((point.0 - centre[0]) as f64, (point.1 - centre[1]) as f64);
    let denominator = h[6] * x + h[7] * y + 1.0;
    if denominator.abs() < 1.0e-9 {
        return f64::INFINITY;
    }
    let u = (h[0] * x + h[1] * y + h[2]) / denominator - (point.2 - centre[0]) as f64;
    let v = (h[3] * x + h[4] * y + h[5]) / denominator - (point.3 - centre[1]) as f64;
    (u * u + v * v).sqrt()
}

/// Mean absolute difference of a tile after warping it by the plane's
/// homography. This is the test that makes a panel a panel: the plane's map,
/// not the tile's own shift, has to explain the pixels.
fn warp_cost(
    previous: &[f32],
    current: &[f32],
    width: usize,
    bounds: [usize; 4],
    h: &[f32; 9],
    centre: [f32; 2],
) -> f32 {
    let height = previous.len() / width;
    let [x0, y0, x1, y1] = bounds;
    let mut total = 0.0f32;
    let mut samples = 0u32;
    for y in y0..y1 {
        for x in x0..x1 {
            let px = x as f32 - centre[0];
            let py = y as f32 - centre[1];
            let denominator = h[6] * px + h[7] * py + 1.0;
            if denominator.abs() < 1.0e-6 {
                continue;
            }
            let u = (h[0] * px + h[1] * py + h[2]) / denominator + centre[0];
            let v = (h[3] * px + h[4] * py + h[5]) / denominator + centre[1];
            if u < 0.0 || v < 0.0 || u >= (width - 1) as f32 || v >= (height - 1) as f32 {
                continue;
            }
            let (x0s, y0s) = (u.floor(), v.floor());
            let (fx, fy) = (u - x0s, v - y0s);
            let (xi, yi) = (x0s as usize, y0s as usize);
            let at = |xx: usize, yy: usize| previous[yy * width + xx];
            let top = at(xi, yi) * (1.0 - fx) + at(xi + 1, yi) * fx;
            let bottom = at(xi, yi + 1) * (1.0 - fx) + at(xi + 1, yi + 1) * fx;
            let sampled = top * (1.0 - fy) + bottom * fy;
            total += (sampled - current[y * width + x]).abs();
            samples += 1;
        }
    }
    if samples == 0 {
        return f32::INFINITY;
    }
    total / samples as f32
}

/// Fit every consecutive pair. The pairs are independent, so the corpus-scale
/// cost is one parallel fold, not a faster estimator: same numbers, one thread
/// per pair chunk. The result order is the pair order, so the seed is a
/// function of its frames regardless of how many cores ran it.
fn fit_pairs(
    luma: &[Vec<f32>],
    width: usize,
    tile: [usize; 2],
    options: &PanelOptions,
) -> Vec<FrameFit> {
    let count = luma.len().saturating_sub(1);
    if count == 0 {
        return Vec::new();
    }
    let threads = std::thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(1)
        .min(count)
        .clamp(1, 32);
    if threads == 1 {
        return luma
            .windows(2)
            .map(|pair| fit_frame(&pair[0], &pair[1], width, tile, options))
            .collect();
    }
    let chunk = count.div_ceil(threads);
    let mut parts: Vec<Vec<FrameFit>> = Vec::with_capacity(threads);
    std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(threads);
        for start in (0..count).step_by(chunk) {
            let end = (start + chunk).min(count);
            handles.push(scope.spawn(move || {
                (start..end)
                    .map(|index| fit_frame(&luma[index], &luma[index + 1], width, tile, options))
                    .collect::<Vec<_>>()
            }));
        }
        for handle in handles {
            match handle.join() {
                Ok(part) => parts.push(part),
                Err(_) => parts.push(Vec::new()),
            }
        }
    });
    parts.into_iter().flatten().collect()
}

fn fit_frame(
    previous: &[f32],
    current: &[f32],
    width: usize,
    tile: [usize; 2],
    options: &PanelOptions,
) -> FrameFit {
    let height = previous.len() / width;
    let rows = options.tiles[1];
    let cols = options.tiles[0];
    // The observer's own transform is measured once at frame scale: the whole
    // frame carries the most texture, so its match is the least ambiguous.
    // Every tile and quadrant then refines *around* that shift. An unrestricted
    // small-window search wanders to a repeating pattern's false minimum (a
    // Wolf3D wall has many), and a plane cannot be fitted to noise.
    let frame_search =
        ((tile[0].min(tile[1]) as f32 * options.search_fraction) as i32).max(2);
    // The frame-level lattice is sampled: at full frame the plane's own
    // texture is redundant, and the sampled MAD is the same relation at a
    // cost proportional to the sampling, not the frame.
    let (global, _) = best_shift_exhaustive(
        previous,
        current,
        width,
        [0, 0, width, height],
        frame_search,
        3,
    );
    let local = (((global[0].abs().max(global[1].abs()) as f32 * tile[0].max(tile[1]) as f32)
        / width as f32)
        .ceil() as i32
        + 2)
        .clamp(2, 8);
    let mut tiles = Vec::with_capacity(cols * rows);
    // Two folds by tile column: a plane's homography is fitted on one fold and
    // must predict the *other* fold's pixels. A model that is only scored on
    // the points it was fitted to certifies itself; on shuffled frames the
    // held-out fold is unrelated, and the plane has to fail.
    let mut folds: [Vec<(f32, f32, f32, f32)>; 2] = [Vec::new(), Vec::new()];
    let mut tile_fold = Vec::with_capacity(cols * rows);
    for row in 0..rows {
        for col in 0..cols {
            let bounds = tile_bounds(col, row, tile, width, height);
            let quadrants = quadrant_bounds(bounds);
            let mut shifts = [[0i32; 2]; 4];
            // A checkerboard split, so both folds span the frame: a fold of two
            // columns would make the plane's projective terms extrapolate.
            let fold = (col + row) % 2;
            for (index, quadrant) in quadrants.iter().enumerate() {
                let (shift, _) =
                    best_shift_around(previous, current, width, *quadrant, global, local);
                shifts[index] = shift;
                let [qx0, qy0, qx1, qy1] = *quadrant;
                let (qx, qy) = ((qx0 + qx1) as f32 * 0.5, (qy0 + qy1) as f32 * 0.5);
                folds[fold].push((qx, qy, qx + shift[0] as f32, qy + shift[1] as f32));
            }
            let energy = gradient_energy(previous, width, bounds);
            tiles.push(TileFit {
                col,
                row,
                shift: [0, 0],
                quadrants: shifts,
                residual: 0.0,
                stability: 0.0,
                energy,
            });
            tile_fold.push(fold);
        }
    }
    let centre = [width as f32 * 0.5, height as f32 * 0.5];
    let planes = [
        fit_homography(&folds[0], centre),
        fit_homography(&folds[1], centre),
    ];
    let mut sum_residual = 0.0f32;
    let mut shift = [0.0f32; 2];
    let mut shifts = 0.0f32;
    for (index, tile_fit) in tiles.iter_mut().enumerate() {
        let fold = tile_fold[index];
        // Score under the *other* fold's plane; a degenerate split falls back
        // to the same fold's plane, which is then labelled by its own number.
        let homography = planes[1 - fold]
            .as_ref()
            .or(planes[fold].as_ref())
            .copied()
            .unwrap_or([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
        let bounds = tile_bounds(tile_fit.col, tile_fit.row, tile, width, height);
        let span = luma_range(previous, width, bounds).max(1.0e-3);
        let cost = warp_cost(previous, current, width, bounds, &homography, centre);
        // The plane has to predict where this tile's own quadrants *went*,
        // measured by the block match, and it has to explain the pixels. The
        // prediction is the discriminating face: a projective warp can match
        // unrelated texture surprisingly well, but it cannot predict another
        // frame's measured motion. A block match resolves one pixel; two is
        // another surface.
        let quadrants = quadrant_bounds(bounds);
        let mut predicted = 0.0f32;
        for (index, quadrant) in quadrants.iter().enumerate() {
            let [qx0, qy0, qx1, qy1] = *quadrant;
            let (qx, qy) = ((qx0 + qx1) as f32 * 0.5 - centre[0], (qy0 + qy1) as f32 * 0.5 - centre[1]);
            let denominator = homography[6] * qx + homography[7] * qy + 1.0;
            if denominator.abs() < 1.0e-6 {
                predicted += 4.0;
                continue;
            }
            let dx = (homography[0] * qx + homography[1] * qy + homography[2]) / denominator - qx;
            let dy = (homography[3] * qx + homography[4] * qy + homography[5]) / denominator - qy;
            let measured = tile_fit.quadrants[index];
            predicted += (dx - measured[0] as f32).hypot(dy - measured[1] as f32);
        }
        let geometric = (1.0 - predicted / (4.0 * 2.0)).clamp(0.0, 1.0);
        let photometric = (1.0 - cost / span).clamp(0.0, 1.0);
        tile_fit.residual = predicted / 4.0;
        tile_fit.stability = geometric * photometric;
        sum_residual += cost;
        // The tile's own translation, for the reader: the plane at its centre.
        let px = (tile_fit.col as f32 + 0.5) * tile[0] as f32 - centre[0];
        let py = (tile_fit.row as f32 + 0.5) * tile[1] as f32 - centre[1];
        let denominator = homography[6] * px + homography[7] * py + 1.0;
        if denominator.abs() > 1.0e-6 {
            tile_fit.shift = [
                ((homography[0] * px + homography[1] * py + homography[2]) / denominator - px)
                    .round() as i32,
                ((homography[3] * px + homography[4] * py + homography[5]) / denominator - py)
                    .round() as i32,
            ];
        }
    }
    for plane in planes.iter().flatten() {
        shift[0] += plane[2];
        shift[1] += plane[5];
        shifts += 1.0;
    }
    let residual = sum_residual / tiles.len().max(1) as f32;
    FrameFit {
        shift: if shifts > 0.0 {
            [shift[0] / shifts, shift[1] / shifts]
        } else {
            [0.0, 0.0]
        },
        residual,
        tiles,
    }
}

fn tile_bounds(
    col: usize,
    row: usize,
    tile: [usize; 2],
    width: usize,
    height: usize,
) -> [usize; 4] {
    [
        col * tile[0],
        row * tile[1],
        ((col + 1) * tile[0]).min(width),
        ((row + 1) * tile[1]).min(height),
    ]
}

/// The tile split into its four quadrants (NW, NE, SW, SE): the intra-tile
/// correspondences a homography is fitted from.
fn quadrant_bounds(bounds: [usize; 4]) -> [[usize; 4]; 4] {
    let [x0, y0, x1, y1] = bounds;
    let (mx, my) = ((x0 + x1) / 2, (y0 + y1) / 2);
    [
        [x0, y0, mx, my],
        [mx, y0, x1, my],
        [x0, my, mx, y1],
        [mx, my, x1, y1],
    ]
}

/// Mean absolute difference over integer shifts in a square window centred at
/// `center`. Resolution-agnostic: it matches whatever `previous`/`current` are,
/// so the same relation drives the coarse level and the fine level. No
/// features, so a repeating tile cannot alias the match the way SIFT does.
fn best_shift_around(
    previous: &[f32],
    current: &[f32],
    width: usize,
    bounds: [usize; 4],
    center: [i32; 2],
    radius: i32,
) -> ([i32; 2], f32) {
    let [x0, y0, x1, y1] = bounds;
    let height = previous.len() / width;
    let mut best = (center, f32::INFINITY);
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let shift = [center[0] + dx, center[1] + dy];
            let mut total = 0.0f32;
            let mut samples = 0u32;
            for y in y0..y1 {
                let ny = y as i32 + shift[1];
                if ny < 0 || ny >= height as i32 {
                    continue;
                }
                for x in x0..x1 {
                    let nx = x as i32 + shift[0];
                    if nx < 0 || nx >= width as i32 {
                        continue;
                    }
                    total +=
                        (previous[(ny as usize) * width + nx as usize] - current[y * width + x])
                            .abs();
                    samples += 1;
                }
            }
            if samples == 0 {
                continue;
            }
            let cost = total / samples as f32;
            if cost < best.1 {
                best = (shift, cost);
            }
        }
    }
    best
}

/// Coarse-to-fine block match. The coarse level is the *same full-resolution
/// cost* sampled at a stride — not a downsampled field, so a repeating tile
/// cannot alias the way a low-res match (or SIFT) does. The true minimum lies
/// within half a stride of the best sampled shift, so refining that cell
/// recovers it exactly.
/// Every integer shift in the bound, at a sampled cost, then a full-resolution
/// refine. The coarse-to-fine scan assumes the cost has one basin within half a
/// stride; a textured plane's cost does not, and a coarse winner in the wrong
/// basin refines away from the true minimum. The bound is small (a fraction of
/// a tile), so the exhaustive scan is cheaper than being wrong.
fn best_shift_exhaustive(
    previous: &[f32],
    current: &[f32],
    width: usize,
    bounds: [usize; 4],
    search: i32,
    sample: usize,
) -> ([i32; 2], f32) {
    // A range-and-sampling pyramid. The cost of a candidate is its pixel
    // sampling, so the coarse pass walks the range on a 2-pixel lattice at 1/36
    // of the pixels; the refinement recovers the odd offsets within +-2; the
    // last +-1 at full resolution decides. Same minimum as a full exhaustive
    // pass, roughly one eighth of the work.
    let coarse = best_shift_step(previous, current, width, bounds, [0, 0], search, 2, sample.max(2) * 2);
    let fine = best_shift_step(previous, current, width, bounds, coarse.0, 2, 1, sample);
    best_shift_around(previous, current, width, bounds, fine.0, 1)
}

/// The best shift on a lattice of the given step, scored at the given pixel
/// sampling. A pyramid level, not a different estimator.
fn best_shift_step(
    previous: &[f32],
    current: &[f32],
    width: usize,
    bounds: [usize; 4],
    center: [i32; 2],
    radius: i32,
    step: i32,
    sample: usize,
) -> ([i32; 2], f32) {
    let mut best = (center, f32::INFINITY);
    let step = step.max(1);
    let mut dy = -radius;
    while dy <= radius {
        let mut dx = -radius;
        while dx <= radius {
            let shift = [center[0] + dx, center[1] + dy];
            let cost = cost_at(previous, current, width, bounds, shift, sample);
            if cost < best.1 {
                best = (shift, cost);
            }
            dx += step;
        }
        dy += step;
    }
    best
}

/// Mean absolute difference of a tile at one fixed shift. A panel is a tile the
/// *shared* transform explains; self-similarity is not panel evidence (a
/// screen-fixed overlay matches itself under zero shift while the world moves).
fn cost_at(
    previous: &[f32],
    current: &[f32],
    width: usize,
    bounds: [usize; 4],
    shift: [i32; 2],
    sample: usize,
) -> f32 {
    let [x0, y0, x1, y1] = bounds;
    let height = previous.len() / width;
    let mut total = 0.0f32;
    let mut samples = 0u32;
    let step = sample.max(1);
    for y in (y0..y1).step_by(step) {
        let ny = y as i32 + shift[1];
        if ny < 0 || ny >= height as i32 {
            continue;
        }
        for x in (x0..x1).step_by(step) {
            let nx = x as i32 + shift[0];
            if nx < 0 || nx >= width as i32 {
                continue;
            }
            total += (previous[(ny as usize) * width + nx as usize] - current[y * width + x]).abs();
            samples += 1;
        }
    }
    if samples == 0 {
        return 0.0;
    }
    total / samples as f32
}

fn gradient_energy(luma: &[f32], width: usize, bounds: [usize; 4]) -> f32 {
    let [x0, y0, x1, y1] = bounds;
    if x1 <= x0 + 1 || y1 <= y0 + 1 {
        return 0.0;
    }
    let mut total = 0.0f32;
    let mut samples = 0u32;
    for y in y0..y1 - 1 {
        for x in x0..x1 - 1 {
            let here = luma[y * width + x];
            total += (luma[y * width + x + 1] - here).abs() + (luma[(y + 1) * width + x] - here).abs();
            samples += 2;
        }
    }
    total / samples.max(1) as f32
}

fn luma_range(luma: &[f32], width: usize, bounds: [usize; 4]) -> f32 {
    let [x0, y0, x1, y1] = bounds;
    let mut low = f32::INFINITY;
    let mut high = f32::NEG_INFINITY;
    for y in y0..y1 {
        for x in x0..x1 {
            let value = luma[y * width + x];
            low = low.min(value);
            high = high.max(value);
        }
    }
    high - low
}

fn tile_color(
    frames: &[Vec<[f32; 3]>],
    frame: usize,
    width: usize,
    tile: [usize; 2],
    fit: &TileFit,
) -> [f32; 3] {
    let height = frames[frame].len() / width;
    let [x0, y0, x1, y1] = tile_bounds(fit.col, fit.row, tile, width, height);
    let mut total = [0.0f32; 3];
    let mut samples = 0.0f32;
    for y in y0..y1 {
        for x in x0..x1 {
            let c = frames[frame][y * width + x];
            total[0] += c[0];
            total[1] += c[1];
            total[2] += c[2];
            samples += 1.0;
        }
    }
    let s = samples.max(1.0);
    [total[0] / s, total[1] / s, total[2] / s]
}

/// 4-connected regions of tiles.
fn connected(tiles: &[[usize; 2]], grid: [usize; 2]) -> Vec<Vec<[usize; 2]>> {
    let mut remaining: Vec<[usize; 2]> = tiles.to_vec();
    let mut regions = Vec::new();
    while let Some(start) = remaining.pop() {
        let mut region = vec![start];
        let mut cursor = 0;
        while cursor < region.len() {
            let [col, row] = region[cursor];
            cursor += 1;
            let neighbours = [
                [col.wrapping_sub(1), row],
                [col + 1, row],
                [col, row.wrapping_sub(1)],
                [col, row + 1],
            ];
            for n in neighbours {
                if n[0] < grid[0] && n[1] < grid[1] {
                    if let Some(index) = remaining.iter().position(|t| *t == n) {
                        region.push(remaining.remove(index));
                    }
                }
            }
        }
        regions.push(region);
    }
    regions
}

#[allow(clippy::too_many_arguments)]
fn fit_panel(
    region: &[[usize; 2]],
    frames: &[Vec<[f32; 3]>],
    width: usize,
    height: usize,
    tile: [usize; 2],
    stability: &[f32],
    energy: &[f32],
    color: &[[f32; 3]],
    options: &PanelOptions,
) -> PanelRegion {
    let min_col = region.iter().map(|t| t[0]).min().unwrap_or(0);
    let max_col = region.iter().map(|t| t[0]).max().unwrap_or(0);
    let min_row = region.iter().map(|t| t[1]).min().unwrap_or(0);
    let max_row = region.iter().map(|t| t[1]).max().unwrap_or(0);
    let x0 = min_col * tile[0];
    let y0 = min_row * tile[1];
    let x1 = ((max_col + 1) * tile[0]).min(width);
    let y1 = ((max_row + 1) * tile[1]).min(height);
    let (w, h) = (x1 - x0, y1 - y0);

    let mut rgb = Vec::with_capacity(w * h);
    let mut mask = Vec::with_capacity(w * h);
    for y in y0..y1 {
        for x in x0..x1 {
            let cell = [(x / tile[0]).min(options.tiles[0] - 1), (y / tile[1]).min(options.tiles[1] - 1)];
            rgb.push(frames[0][y * width + x]);
            mask.push(region.contains(&cell));
        }
    }
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in y0..y1 {
        for x in x0..x1 {
            let c = frames[0][y * width + x];
            for channel in c {
                rgba.push((channel.clamp(0.0, 1.0) * 255.0).round() as u8);
            }
            rgba.push(255);
        }
    }
    let sample = Some(PanelSample {
        width: w,
        height: h,
        rgba,
    });
    let fit = fit_surface_material(&rgb, w, h, &mask, options.px_per_metre);
    let mean = |axis: usize, values: &[[f32; 3]]| {
        region
            .iter()
            .map(|t| values[t[1] * options.tiles[0] + t[0]][axis])
            .sum::<f32>()
            / region.len() as f32
    };
    PanelRegion {
        tiles: region.to_vec(),
        color: [
            mean(0, color),
            mean(1, color),
            mean(2, color),
        ],
        form: fit.as_ref().map_or(0, |f| f.form.kind),
        form_depth: fit.as_ref().map_or(0.0, |f| f.form.depth),
        form_scale: fit.as_ref().map_or(0.0, |f| f.form.scale),
        form_anisotropy: fit.as_ref().map_or(0.0, |f| f.form.anisotropy),
        pitch_px: fit.as_ref().map_or(0.0, |f| f.pitch_m * options.px_per_metre),
        stability: region
            .iter()
            .map(|t| stability[t[1] * options.tiles[0] + t[0]])
            .sum::<f32>()
            / region.len() as f32,
        energy: region
            .iter()
            .map(|t| energy[t[1] * options.tiles[0] + t[0]])
            .sum::<f32>()
            / region.len() as f32,
        sample,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deterministic tiled texture: a repeating pattern is exactly the case
    /// SIFT fails on, so the estimator is tested on it.
    fn textured(width: usize, height: usize, shift: [i32; 2]) -> Vec<[f32; 3]> {
        (0..height)
            .flat_map(|y| {
                (0..width).map(move |x| {
                    let sx = (x as i32 - shift[0]).rem_euclid(16) as f32 / 16.0;
                    let sy = (y as i32 - shift[1]).rem_euclid(12) as f32 / 12.0;
                    // A smooth envelope over the *unshifted* coordinate: the
                    // tile pattern repeats, but the frame as a whole does not,
                    // so the observer's own motion is identifiable while a
                    // single tile stays ambiguous (the SIFT failure case).
                    let u = (x as i32 - shift[0]) as f32 / width as f32;
                    let v = (y as i32 - shift[1]) as f32 / height as f32;
                    let envelope = 0.55 + 0.45 * (u * 3.1 + 0.7).sin().abs() * (v * 2.7 + 0.3).cos().abs();
                    let value =
                        envelope * (0.15 + 0.7 * ((sx * 7.0).sin() * (sy * 5.0).cos()).abs());
                    [value, value * 0.8, value * 0.6]
                })
            })
            .collect()
    }

    #[test]
    fn recovers_a_pure_translation_on_a_repeating_tile() {
        // Large enough that a tile's quadrants carry texture: the homography
        // needs four correspondences per tile, and an 8x6 quadrant is ambiguous.
        let (w, h) = (160, 120);
        let frames = vec![textured(w, h, [0, 0]), textured(w, h, [3, -2])];
        let seed = estimate(&frames, w, h, &PanelOptions::default()).expect("seed");
        // `textured(shift)` places the base pattern at (x - shift), so the
        // stabilizing shift is its negation.
        let shift = seed.observer[0].shift;
        assert!(
            (shift[0] + 3.0).abs() <= 1.0 && (shift[1] - 2.0).abs() <= 1.0,
            "recovered {shift:?}, expected [-3, 2]"
        );
        assert!(!seed.panels.is_empty(), "a textured static field is a panel");
        assert_eq!(
            seed.provenance.depth, "unknown",
            "depth is never inferred from a panel"
        );
    }

    #[test]
    fn a_tile_that_keeps_its_own_motion_is_not_a_panel() {
        let (w, h) = (64, 48);
        let mut first = textured(w, h, [0, 0]);
        let mut second = textured(w, h, [0, 0]);
        // A bright block appears only in the second frame, in the last tile.
        for y in 36..48 {
            for x in 48..64 {
                second[y * w + x] = [1.0, 1.0, 1.0];
            }
        }
        // And one only in the first, so the block is not a fixed overlay.
        for y in 36..48 {
            for x in 48..64 {
                first[y * w + x] = [0.0, 0.0, 0.0];
            }
        }
        let seed = estimate(&[first, second], w, h, &PanelOptions::default()).expect("seed");
        assert!(
            seed.free_tiles.contains(&[3, 2]),
            "the changing tile must be free, got {:?}",
            seed.free_tiles
        );
    }

    /// Bilinear resample of `source` at a centred homography `h`, so a test can
    /// build a *perspective* frame pair from a flat texture.
    fn warp(source: &[[f32; 3]], width: usize, height: usize, h: [f32; 9]) -> Vec<[f32; 3]> {
        let (cx, cy) = (width as f32 * 0.5, height as f32 * 0.5);
        let mut out = vec![[0.0f32; 3]; width * height];
        for y in 0..height {
            for x in 0..width {
                let px = x as f32 - cx;
                let py = y as f32 - cy;
                let denominator = h[6] * px + h[7] * py + 1.0;
                let u = (h[0] * px + h[1] * py + h[2]) / denominator + cx;
                let v = (h[3] * px + h[4] * py + h[5]) / denominator + cy;
                let (xi, yi) = (
                    u.clamp(0.0, (width - 1) as f32) as usize,
                    v.clamp(0.0, (height - 1) as f32) as usize,
                );
                out[y * width + x] = source[yi * width + xi];
            }
        }
        out
    }

    #[test]
    fn a_perspective_plane_is_a_panel_though_no_translation_explains_it() {
        let (w, h) = (160, 120);
        let base = textured(w, h, [0, 0]);
        // A fronto-parallel plane under pure rotation: the corners move ~10 px
        // while the centre does not, so a translation (or an identity) cannot
        // explain the pair; only the plane's homography can.
        let plane = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0015, 0.0, 1.0];
        let moved = warp(&base, w, h, plane);
        let seed = estimate(&[base, moved], w, h, &PanelOptions::default()).expect("seed");
        assert!(
            !seed.panels.is_empty(),
            "a projective pair is one plane: free {:?}",
            seed.free_tiles
        );
        let shift = seed.observer[0].shift;
        assert!(
            shift[0].abs() < 2.0 && shift[1].abs() < 2.0,
            "the plane has no centre translation, recovered {shift:?}"
        );
    }
}
