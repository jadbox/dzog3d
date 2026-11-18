//! Visible-shadow ground truth: a per-cell CPU ray reference on a wall with a
//! capsule occluder. This is the target a shadow representation must match.

const W: usize = 256;
const H: usize = 256;
const WALL_MIN: [f32; 2] = [-6.0, 0.0];
const WALL_MAX: [f32; 2] = [6.0, 6.0];
const LIGHT: [f32; 3] = [0.0, 5.0, 4.0];
const CAPSULE_A: [f32; 3] = [1.0, 1.0, 2.0];
const CAPSULE_B: [f32; 3] = [1.0, 4.0, 2.0];
const CAPSULE_RADIUS: f32 = 0.25;

fn ray_segment_distance(
    ro: [f32; 3],
    rd: [f32; 3],
    a: [f32; 3],
    b: [f32; 3],
) -> (f32, f32) {
    let ba = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let pa = [ro[0] - a[0], ro[1] - a[1], ro[2] - a[2]];
    let rba = rd[0] * ba[0] + rd[1] * ba[1] + rd[2] * ba[2];
    let paba = pa[0] * ba[0] + pa[1] * ba[1] + pa[2] * ba[2];
    let rdra = rd[0] * rd[0] + rd[1] * rd[1] + rd[2] * rd[2];
    let denom = rdra * (ba[0] * ba[0] + ba[1] * ba[1] + ba[2] * ba[2]) - rba * rba;
    let s = if denom.abs() <= 1.0e-6 {
        0.0
    } else {
        ((rdra * paba - rba * (pa[0] * rd[0] + pa[1] * rd[1] + pa[2] * rd[2])) / denom)
            .clamp(0.0, 1.0)
    };
    let q = [a[0] + ba[0] * s, a[1] + ba[1] * s, a[2] + ba[2] * s];
    let d = [q[0] - ro[0], q[1] - ro[1], q[2] - ro[2]];
    let t = (d[0] * rd[0] + d[1] * rd[1] + d[2] * rd[2]).max(0.0);
    let closest = [ro[0] + rd[0] * t, ro[1] + rd[1] * t, ro[2] + rd[2] * t];
    let off = [closest[0] - q[0], closest[1] - q[1], closest[2] - q[2]];
    ((off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt(), t)
}

fn occluded(p: [f32; 3]) -> bool {
    let to_light = [LIGHT[0] - p[0], LIGHT[1] - p[1], LIGHT[2] - p[2]];
    let length = (to_light[0] * to_light[0]
        + to_light[1] * to_light[1]
        + to_light[2] * to_light[2])
        .sqrt();
    if length <= 1.0e-6 {
        return false;
    }
    let dir = [
        to_light[0] / length,
        to_light[1] / length,
        to_light[2] / length,
    ];
    let (distance, t) = ray_segment_distance(p, dir, CAPSULE_A, CAPSULE_B);
    distance < CAPSULE_RADIUS && t < length
}

fn main() -> Result<(), String> {
    let mut px = vec![0u8; W * H * 4];
    let mut shadow_px = 0usize;
    let mut min_x = W;
    let mut min_y = H;
    let mut max_x = 0usize;
    let mut max_y = 0usize;
    for y in 0..H {
        for x in 0..W {
            let u = (x as f32 + 0.5) / W as f32;
            let v = (y as f32 + 0.5) / H as f32;
            let p = [
                WALL_MIN[0] + u * (WALL_MAX[0] - WALL_MIN[0]),
                WALL_MIN[1] + v * (WALL_MAX[1] - WALL_MIN[1]),
                0.0,
            ];
            let shadow = occluded(p);
            let value = if shadow { 32u8 } else { 220u8 };
            let offset = (y * W + x) * 4;
            px[offset] = value;
            px[offset + 1] = value;
            px[offset + 2] = value;
            px[offset + 3] = 255;
            if shadow {
                shadow_px += 1;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    let total = (W * H) as f64;
    let fraction = shadow_px as f64 / total;
    let width = max_x.saturating_sub(min_x);
    let height = max_y.saturating_sub(min_y);
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    image::save_buffer(
        "out/shadow_reference.png",
        &px,
        W as u32,
        H as u32,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    println!(
        "shadow_reference: {W}x{H} shadow {:.4} px {} bbox {min_x},{min_y}..{max_x},{max_y} ({width}x{height}) png out/shadow_reference.png",
        fraction, shadow_px
    );
    if !(0.01..=0.30).contains(&fraction) {
        return Err(format!("shadow fraction {fraction:.4} is not localized"));
    }
    if width < 8 || height < 8 {
        return Err("shadow is not a visible region".into());
    }
    Ok(())
}
