//! Camera recovery from the corridor's projective line family.
//!
//! Long image lines are detected by a Hough transform. Their pair-wise meets
//! are the vanishing points; the corridor axis (z) and the transverse (x) line
//! families are two orthogonal world directions. With the principal point at
//! the image centre, their image meets give the focal length:
//!
//! `f² = -(vz - c) · (vx - c)`
//!
//! and the z vanishing point then gives yaw and pitch. This is a projective
//! observer measurement, not a fitted style parameter.

use std::f32::consts::PI;

use rheo_algebra::pga::{Line2, Point2};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraProposal {
    pub yaw: f32,
    pub pitch: f32,
    pub fov_deg: f32,
    pub z_vp: [f32; 2],
    pub x_vp: [f32; 2],
    pub support: usize,
    pub lines: usize,
    /// True only when a second finite orthogonal family determined the fov.
    /// A one-point corridor leaves fov underdetermined; the prior is 70°.
    pub fov_observed: bool,
}

#[derive(Clone, Copy, Debug)]
struct HoughLine {
    line: Line2,
    votes: u32,
}

/// Detect the dominant line families and recover the camera orientation/fov.
/// Returns `None` when the image has no convincing two-family vanishing pair.
pub fn estimate_camera(rgba: &[u8], width: u32, height: u32) -> Option<CameraProposal> {
    let width = width as usize;
    let height = height as usize;
    if width < 32 || height < 32 || rgba.len() != width * height * 4 {
        return None;
    }
    let trace = std::env::var("RHEO_CAMERA_TRACE").is_ok();
    let gray = grayscale(rgba, width, height);
    let lines = hough_lines(&gray, width, height);
    if trace {
        eprintln!("camera trace: {} hough lines", lines.len());
        for line in lines.iter().take(12) {
            eprintln!(
                "  line votes {} normal {:.2} rho {:.1}",
                line.votes,
                line.line.normal_angle(),
                -line.line.c
            );
        }
    }
    if lines.len() < 6 {
        return None;
    }
    let vps = vanishing_points(&lines, width, height);
    if trace {
        eprintln!("camera trace: {} vanishing candidates", vps.len());
        for vp in &vps {
            eprintln!(
                "  vp [{:.1}, {:.1}] support {} votes {}",
                vp.point[0], vp.point[1], vp.support, vp.votes
            );
        }
    }
    if vps.len() < 2 {
        return None;
    }
    let cx = width as f32 * 0.5;
    let cy = height as f32 * 0.5;
    // The corridor axis projects near the principal point: choose the
    // strongest convergence within 30% of the short side, else the closest.
    let radius = 0.40 * width.min(height) as f32;
    let near_center = |vp: &&Vanishing| (vp.point[0] - cx).hypot(vp.point[1] - cy) <= radius;
    let z = vps
        .iter()
        .filter(|vp| near_center(vp) && vp.support >= 4)
        .max_by(|a, b| {
            let da = (a.point[0] - cx).hypot(a.point[1] - cy);
            let db = (b.point[0] - cx).hypot(b.point[1] - cy);
            (a.support as f32 - da / 5.0).total_cmp(&(b.support as f32 - db / 5.0))
        })
        .copied()
        .or_else(|| {
            vps.iter()
                .min_by(|a, b| {
                    let da = (a.point[0] - cx).hypot(a.point[1] - cy);
                    let db = (b.point[0] - cx).hypot(b.point[1] - cy);
                    da.total_cmp(&db)
                })
                .copied()
        })?;
    if trace {
        eprintln!("camera trace: z vp [{:.1}, {:.1}]", z.point[0], z.point[1]);
    }
    let mut best: Option<(CameraProposal, f32)> = None;
    for other in &vps {
        if (other.point[0] - z.point[0]).abs() < 8.0 && (other.point[1] - z.point[1]).abs() < 8.0 {
            continue;
        }
        let f2 =
            -(z.point[0] - cx) * (other.point[0] - cx) - (z.point[1] - cy) * (other.point[1] - cy);
        if f2 <= 0.0 {
            continue;
        }
        let focal = f2.sqrt();
        if !(0.20 * width as f32..=6.0 * width as f32).contains(&focal) {
            continue;
        }
        let fov_deg = 2.0 * ((height as f32 * 0.5) / focal).atan().to_degrees();
        if trace {
            eprintln!(
                "  pair vp [{:.1}, {:.1}] f2 {:.0} f {:.1} fov {:.2}",
                other.point[0], other.point[1], f2, focal, fov_deg
            );
        }
        if !(35.0..=115.0).contains(&fov_deg) {
            continue;
        }
        let yaw = -((z.point[0] - cx) / focal).atan();
        let pitch = ((z.point[1] - cy) / focal).atan();
        let proposal = CameraProposal {
            yaw,
            pitch,
            fov_deg,
            z_vp: z.point,
            x_vp: other.point,
            support: z.support.min(other.support),
            lines: lines.len(),
            fov_observed: true,
        };
        // An orthogonal corridor family lives on the horizon (x lines) or
        // the vertical centre (y lines); penalize off-axis high-vote clusters.
        let axis_penalty = (other.point[1] - z.point[1])
            .abs()
            .min((other.point[0] - cx).abs());
        let score = (z.votes + other.votes) as f32 - 100.0 * axis_penalty;
        if best
            .as_ref()
            .is_none_or(|(_, best_score)| score > *best_score)
        {
            best = Some((proposal, score));
        }
    }
    if let Some((proposal, _)) = best {
        return Some(proposal);
    }
    // One-point fallback: yaw/pitch are still measured from the corridor z VP;
    // fov is a prior because no finite orthogonal partner exists.
    let focal = (height as f32 * 0.5) / (35.0f32.to_radians()).tan();
    let yaw = -((z.point[0] - cx) / focal).atan();
    let pitch = ((z.point[1] - cy) / focal).atan();
    Some(CameraProposal {
        yaw,
        pitch,
        fov_deg: 70.0,
        z_vp: z.point,
        x_vp: [cx, cy],
        support: z.support,
        lines: lines.len(),
        fov_observed: false,
    })
}

fn grayscale(rgba: &[u8], width: usize, height: usize) -> Vec<f32> {
    let mut gray = Vec::with_capacity(width * height);
    for pixel in rgba.chunks_exact(4) {
        gray.push(
            (0.2126 * pixel[0] as f32 + 0.7152 * pixel[1] as f32 + 0.0722 * pixel[2] as f32)
                / 255.0,
        );
    }
    gray
}

fn hough_lines(gray: &[f32], width: usize, height: usize) -> Vec<HoughLine> {
    let diag = ((width * width + height * height) as f32).sqrt();
    let rho_step = 1.5f32;
    let rho_bins = (2.0 * diag / rho_step).ceil() as usize + 1;
    let theta_bins = 180usize;
    let mut accumulator = vec![0u32; theta_bins * rho_bins];
    let mut edge = 0usize;
    for y in 2..height.saturating_sub(2) {
        for x in 2..width.saturating_sub(2) {
            let index = y * width + x;
            let gx = gray[index + 1] - gray[index - 1];
            let gy = gray[index + width] - gray[index - width];
            if gx * gx + gy * gy < 0.008 {
                continue;
            }
            edge += 1;
            for theta_index in 0..theta_bins {
                let theta = theta_index as f32 * PI / 180.0;
                let rho = x as f32 * theta.cos() + y as f32 * theta.sin();
                let bin = ((rho + diag) / rho_step).round() as usize;
                if bin < rho_bins {
                    accumulator[theta_index * rho_bins + bin] += 1;
                }
            }
        }
    }
    if edge < 200 {
        return Vec::new();
    }
    let mut candidates = Vec::new();
    for theta_index in 0..theta_bins {
        for rho_index in 2..rho_bins - 2 {
            let votes = accumulator[theta_index * rho_bins + rho_index];
            if votes < 22 {
                continue;
            }
            let mut peak = true;
            'window: for dt in -2i32..=2 {
                for dr in -2i32..=2 {
                    if dt == 0 && dr == 0 {
                        continue;
                    }
                    let t = (theta_index as i32 + dt).rem_euclid(theta_bins as i32) as usize;
                    let r = (rho_index as i32 + dr) as usize;
                    if accumulator[t * rho_bins + r] > votes {
                        peak = false;
                        break 'window;
                    }
                }
            }
            if !peak {
                continue;
            }
            let theta = theta_index as f32 * PI / 180.0;
            let rho = rho_index as f32 * rho_step - diag;
            let Some(line) = Line2::new(theta.cos(), theta.sin(), -rho).normalized() else {
                continue;
            };
            candidates.push(HoughLine { line, votes });
        }
    }
    candidates.sort_by(|a, b| b.votes.cmp(&a.votes));
    let mut lines: Vec<HoughLine> = Vec::new();
    for candidate in candidates {
        let rho = -candidate.line.c;
        let duplicate = lines.iter().any(|existing| {
            let angle = wrap_pi(candidate.line.normal_angle() - existing.line.normal_angle());
            angle.abs() < 0.030 && (rho + existing.line.c).abs() < 4.0
        });
        if !duplicate {
            lines.push(candidate);
            if lines.len() >= 160 {
                break;
            }
        }
    }
    lines
}

#[derive(Clone, Copy, Debug)]
struct Vanishing {
    point: [f32; 2],
    support: usize,
    votes: u32,
}

fn vanishing_points(lines: &[HoughLine], width: usize, height: usize) -> Vec<Vanishing> {
    let mut candidates: Vec<Vanishing> = Vec::new();
    for first in 0..lines.len() {
        for second in first + 1..lines.len() {
            let angle =
                wrap_pi(lines[first].line.normal_angle() - lines[second].line.normal_angle());
            if angle.sin().abs() < 0.08 {
                continue;
            }
            let Some(meet) = lines[first].line.meet(&lines[second].line) else {
                continue;
            };
            let Some([x, y]) = meet.euclidean() else {
                continue;
            };
            if !x.is_finite()
                || !y.is_finite()
                || x.abs() > width as f32 * 8.0
                || y.abs() > height as f32 * 8.0
            {
                continue;
            }
            let mut support = 0usize;
            let mut votes = 0u32;
            for line in lines {
                let Some(distance) = line.line.distance_to(Point2::new(x, y)) else {
                    continue;
                };
                if distance.abs() < 5.0 {
                    support += 1;
                    votes += line.votes;
                }
            }
            if support >= 3 {
                candidates.push(Vanishing {
                    point: [x, y],
                    support,
                    votes,
                });
            }
        }
    }
    candidates.sort_by(|a, b| b.votes.cmp(&a.votes));
    let mut vps: Vec<Vanishing> = Vec::new();
    for candidate in candidates {
        let duplicate = vps.iter().any(|existing| {
            (existing.point[0] - candidate.point[0]).abs() < 28.0
                && (existing.point[1] - candidate.point[1]).abs() < 28.0
        });
        if !duplicate {
            vps.push(candidate);
            if vps.len() >= 20 {
                break;
            }
        }
    }
    vps
}

fn wrap_pi(mut angle: f32) -> f32 {
    while angle > PI * 0.5 {
        angle -= PI;
    }
    while angle < -PI * 0.5 {
        angle += PI;
    }
    angle
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw_line(rgba: &mut [u8], width: usize, height: usize, a: [f32; 2], b: [f32; 2]) {
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let steps = dx.abs().max(dy.abs()).max(1.0).ceil() as usize;
        for step in 0..=steps {
            let t = step as f32 / steps as f32;
            let x = (a[0] + dx * t).round() as i32;
            let y = (a[1] + dy * t).round() as i32;
            for oy in -1..=1 {
                for ox in -1..=1 {
                    let px = x + ox;
                    let py = y + oy;
                    if px >= 0 && py >= 0 && (px as usize) < width && (py as usize) < height {
                        let index = ((py as usize) * width + px as usize) * 4;
                        rgba[index] = 235;
                        rgba[index + 1] = 235;
                        rgba[index + 2] = 235;
                        rgba[index + 3] = 255;
                    }
                }
            }
        }
    }

    fn synthetic_corridor(yaw: f32, pitch: f32, fov: f32, width: usize, height: usize) -> Vec<u8> {
        let mut rgba = vec![35u8; width * height * 4];
        for pixel in rgba.chunks_exact_mut(4) {
            pixel[3] = 255;
        }
        let f = (height as f32 * 0.5) / (fov.to_radians() * 0.5).tan();
        let c = [width as f32 * 0.5, height as f32 * 0.5];
        let z = [c[0] - f * yaw.tan(), c[1] + f * pitch.tan()];
        let x = [
            c[0] + f * yaw.cos() / (yaw.sin() * pitch.cos()),
            c[1] + f * pitch.tan(),
        ];
        for index in 0..10 {
            let t = index as f32 / 9.0;
            let edge = [t * width as f32, height as f32 - 1.0];
            draw_line(&mut rgba, width, height, z, edge);
        }
        for index in 0..8 {
            let t = index as f32 / 7.0;
            let edge = [width as f32 - 1.0, t * height as f32];
            draw_line(&mut rgba, width, height, x, edge);
        }
        rgba
    }

    #[test]
    fn hough_path_recovers_known_fov_from_two_finite_vps() {
        let width = 960usize;
        let height = 540usize;
        let rgba = synthetic_corridor(0.50, 0.05, 100.0, width, height);
        let proposal = estimate_camera(&rgba, width as u32, height as u32).expect("camera");
        assert!(proposal.fov_observed, "expected a finite orthogonal pair");
        assert!(
            (proposal.fov_deg - 100.0).abs() < 2.0,
            "fov {}",
            proposal.fov_deg
        );
        assert!((proposal.yaw - 0.50).abs() < 0.03, "yaw {}", proposal.yaw);
        assert!(
            (proposal.pitch - 0.05).abs() < 0.03,
            "pitch {}",
            proposal.pitch
        );
    }

    #[test]
    fn projective_camera_recovers_known_fov_and_pose() {
        let width = 960.0f32;
        let height = 540.0f32;
        let cx = width * 0.5;
        let cy = height * 0.5;
        let fov = 70.0f32.to_radians();
        let focal = (height * 0.5) / (fov * 0.5).tan();
        let yaw = 0.10f32;
        let pitch = 0.045f32;
        // Image of world +z and world +x from the pinhole equations used by
        // RoomCamera. Their meets are the two corridor vanishing points.
        let z = [cx - focal * yaw.tan(), cy + focal * pitch.tan()];
        let x = [
            cx + focal * yaw.cos() / (yaw.sin() * pitch.cos()),
            cy + focal * pitch.tan(),
        ];
        let f2 = -(z[0] - cx) * (x[0] - cx) - (z[1] - cy) * (x[1] - cy);
        let recovered = f2.sqrt();
        let recovered_fov = 2.0 * ((height * 0.5) / recovered).atan().to_degrees();
        assert!((recovered_fov - 70.0).abs() < 2.0, "fov {recovered_fov}");
        let recovered_yaw = -((z[0] - cx) / recovered).atan();
        let recovered_pitch = ((z[1] - cy) / recovered).atan();
        assert!((recovered_yaw - yaw).abs() < 0.02);
        assert!((recovered_pitch - pitch).abs() < 0.02);
    }
}
