//! Forward-warp view synthesis: each observed view pushes its own measured
//! depth and radiance into the target camera, and the target reconciles them by
//! occlusion and depth agreement. This is a synthesis pass, not a selector:
//! where several views see the same surface they are averaged; where they
//! disagree the nearer surface wins; holes are filled from their neighbours.
//!
//! Gated by the caller (`RHEO_FORWARD_SYNTH=1`); it writes only the pixels it
//! fills, so the field's own render remains behind it.

use crate::play::ObservedView;
use rheo_dzog_render::room::RoomCamera;

fn basis(yaw: f32, pitch: f32) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let forward = [yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()];
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    };
    let mut right = cross([0.0, 1.0, 0.0], forward);
    let n = (right[0] * right[0] + right[1] * right[1] + right[2] * right[2]).sqrt().max(1e-9);
    right = [right[0] / n, right[1] / n, right[2] / n];
    let up = cross(right, forward);
    (forward, right, up)
}

/// Synthesize `rgba` at `camera` from the observed views' depth and radiance.
/// Returns the fraction of pixels written.
pub(crate) fn forward_synthesize(
    rgba: &mut [u8],
    width: usize,
    height: usize,
    camera: &RoomCamera,
    views: &[ObservedView],
    gauge: f32,
    max_views: usize,
    stride: usize,
) -> f32 {
    if width < 2 || height < 2 || rgba.len() < width * height * 4 {
        return 0.0;
    }
    let flip_yaw = std::env::var("RHEO_SYNTH_FLIPYAW").is_ok();
    let flip_up = std::env::var("RHEO_SYNTH_FLIPUP").is_ok();
    let yaw = if flip_yaw { camera.yaw + std::f32::consts::PI } else { camera.yaw };
    let (tf, tr, tu) = basis(yaw, camera.pitch);
    let tu = if flip_up { [-tu[0], -tu[1], -tu[2]] } else { tu };
    let focal_t = (height as f32 * 0.5) / (0.5 * camera.fov_deg.to_radians()).tan().max(1e-6);
    let (cx_t, cy_t) = (width as f32 * 0.5, height as f32 * 0.5);
    let n = width * height;
    let mut z = vec![f32::INFINITY; n];
    let mut acc = vec![[0.0f32; 3]; n];
    let mut cnt = vec![0u16; n];
    let tol = 0.04f32;

    let mut ordered: Vec<&ObservedView> = views
        .iter()
        .filter(|v| v.depth_width > 0 && v.depth_height > 0 && v.depth.len() == v.depth_width * v.depth_height)
        .collect();
    ordered.sort_by(|a, b| {
        let da = [a.position[0] - camera.position[0], a.position[1] - camera.position[1], a.position[2] - camera.position[2]];
        let db = [b.position[0] - camera.position[0], b.position[1] - camera.position[1], b.position[2] - camera.position[2]];
        (da[0] * da[0] + da[1] * da[1] + da[2] * da[2])
            .total_cmp(&(db[0] * db[0] + db[1] * db[1] + db[2] * db[2]))
    });
    ordered.truncate(max_views.max(1));

    for view in ordered {
        let (vf, vr, vu) = basis(view.yaw, view.pitch);
        let vh = view.height as f32;
        let vw = view.width as f32;
        let vfx = (vh * 0.5) / (0.5 * view.fov_deg.to_radians()).tan().max(1e-6);
        let (vcx, vcy) = (vw * 0.5, vh * 0.5);
        let (dw, dh) = (view.depth_width, view.depth_height);
        let sx = vw / dw as f32;
        let sy = vh / dh as f32;
        for dy in (0..dh).step_by(stride.max(1)) {
            for dx in (0..dw).step_by(stride.max(1)) {
                let d = view.depth[dy * dw + dx];
                if !(d.is_finite() && d > 0.05 && d < 1000.0) {
                    continue;
                }
                let world = d * gauge;
                // Depth pixels are a different resolution from the image:
                // map the sample to image coordinates before the ray.
                let u_img = (dx as f32 + 0.5) * vw / dw as f32;
                let v_img = (dy as f32 + 0.5) * vh / dh as f32;
                let px = (u_img - vcx) / vfx;
                let py = -(v_img - vcy) / vfx;
                let p = [
                    view.position[0] + world * (vr[0] * px + vu[0] * py + vf[0]),
                    view.position[1] + world * (vr[1] * px + vu[1] * py + vf[1]),
                    view.position[2] + world * (vr[2] * px + vu[2] * py + vf[2]),
                ];
                let off = [
                    p[0] - camera.position[0],
                    p[1] - camera.position[1],
                    p[2] - camera.position[2],
                ];
                let zc = off[0] * tf[0] + off[1] * tf[1] + off[2] * tf[2];
                if zc <= 0.05 {
                    continue;
                }
                let su = cx_t + focal_t * (off[0] * tr[0] + off[1] * tr[1] + off[2] * tr[2]) / zc;
                let sv = cy_t - focal_t * (off[0] * tu[0] + off[1] * tu[1] + off[2] * tu[2]) / zc;
                if su < 1.0 || sv < 1.0 || su >= width as f32 - 2.0 || sv >= height as f32 - 2.0 {
                    continue;
                }
                let ix = (dx as f32 * sx) as usize;
                let iy = (dy as f32 * sy) as usize;
                let at = (iy.min(view.height - 1) * view.width + ix.min(view.width - 1)) * 4;
                let colour = [
                    view.rgba[at] as f32,
                    view.rgba[at + 1] as f32,
                    view.rgba[at + 2] as f32,
                ];
                // 2x2 footprint: a forward warp leaves pinholes, and a splat
                // that covers one pixel of the target is a hole in waiting.
                for (ox, oy) in [(0i32, 0i32), (1, 0), (0, 1), (1, 1)] {
                    let x = (su as i32 + ox).clamp(0, width as i32 - 1) as usize;
                    let y = (sv as i32 + oy).clamp(0, height as i32 - 1) as usize;
                    let k = y * width + x;
                    if zc + tol < z[k] {
                        z[k] = zc;
                        acc[k] = colour;
                        cnt[k] = 1;
                    } else if (zc - z[k]).abs() <= tol {
                        acc[k][0] += colour[0];
                        acc[k][1] += colour[1];
                        acc[k][2] += colour[2];
                        cnt[k] = cnt[k].saturating_add(1);
                    }
                }
            }
        }
    }

    let mut filled = 0usize;
    for k in 0..n {
        if cnt[k] > 0 {
            let c = cnt[k] as f32;
            rgba[k * 4] = (acc[k][0] / c).round().clamp(0.0, 255.0) as u8;
            rgba[k * 4 + 1] = (acc[k][1] / c).round().clamp(0.0, 255.0) as u8;
            rgba[k * 4 + 2] = (acc[k][2] / c).round().clamp(0.0, 255.0) as u8;
            rgba[k * 4 + 3] = 255;
            filled += 1;
        }
    }
    // Hole fill: dilate filled colour into the empty pixels, three passes.
    for _ in 0..3 {
        let snapshot = rgba.to_vec();
        let filled_mask: Vec<bool> = (0..n).map(|k| cnt[k] > 0).collect();
        let mut changed = 0usize;
        for y in 1..height - 1 {
            for x in 1..width - 1 {
                let k = y * width + x;
                if filled_mask[k] {
                    continue;
                }
                let mut sum = [0.0f32; 3];
                let mut m = 0.0f32;
                for (ox, oy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let kk = (y as i32 + oy) as usize * width + (x as i32 + ox) as usize;
                    if filled_mask[kk] {
                        sum[0] += snapshot[kk * 4] as f32;
                        sum[1] += snapshot[kk * 4 + 1] as f32;
                        sum[2] += snapshot[kk * 4 + 2] as f32;
                        m += 1.0;
                    }
                }
                if m > 0.0 {
                    rgba[k * 4] = (sum[0] / m).round() as u8;
                    rgba[k * 4 + 1] = (sum[1] / m).round() as u8;
                    rgba[k * 4 + 2] = (sum[2] / m).round() as u8;
                    rgba[k * 4 + 3] = 255;
                    changed += 1;
                }
            }
        }
        if changed == 0 {
            break;
        }
    }
    filled as f32 / n.max(1) as f32
}
