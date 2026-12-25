//! Deterministic procedural soundtrack for ZogCraft showcase videos.
//!
//! Synthesized from the match event ledger on the one timeline: a wind/drone
//! bed plus material-law impact voices (glass shimmer, metal clank, cloth
//! whoosh, earth thud, stone clack), collapse rumble, mender chimes and
//! re-enfold swell. No external audio assets and no wall-clock reads.

use crate::seed::MemberRole;
use crate::sim::Event;
use std::path::Path;

pub const SAMPLE_RATE: u32 = 44_100;
const TAU: f32 = std::f32::consts::TAU;

fn mix_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

fn hash01(x: u32) -> f32 {
    (mix_u32(x) & 0x00ff_ffff) as f32 / 16_777_216.0
}

fn pan_gains(pan: f32) -> (f32, f32) {
    let p = pan.clamp(-1.0, 1.0);
    (((1.0 - p) * 0.5).sqrt(), ((1.0 + p) * 0.5).sqrt())
}

fn add_voice(
    buf: &mut [f32],
    start_s: f32,
    len_s: f32,
    pan: f32,
    voice: impl Fn(f32, u32) -> f32,
) {
    let sr = SAMPLE_RATE as f32;
    let frames = buf.len() / 2;
    let start = (start_s.max(0.0) * sr).round() as usize;
    let len = (len_s * sr).round() as usize;
    let (gl, gr) = pan_gains(pan);
    for n in 0..len {
        let i = start + n;
        if i >= frames {
            break;
        }
        let t = n as f32 / sr;
        let s = voice(t, n as u32);
        buf[i * 2] += s * gl;
        buf[i * 2 + 1] += s * gr;
    }
}

fn env_decay(t: f32, len: f32) -> f32 {
    let x = (1.0 - t / len).clamp(0.0, 1.0);
    x * x
}

fn pan_of(pos: [f32; 3]) -> f32 {
    (pos[0] / 22.0).clamp(-0.8, 0.8)
}

fn impact_glass(buf: &mut [f32], t: f32, pan: f32) {
    const PARTIALS: [(f32, f32, f32); 5] = [
        (1760.0, 5.5, 0.55),
        (2640.0, 7.0, 0.42),
        (3520.0, 8.5, 0.34),
        (4693.0, 10.0, 0.26),
        (5920.0, 12.0, 0.18),
    ];
    add_voice(buf, t, 0.85, pan, |x, n| {
        let mut s = 0.0;
        for (idx, (f, decay, amp)) in PARTIALS.iter().enumerate() {
            let detune = 1.0 + 0.006 * (idx as f32);
            let env = (1.0 - x / 0.85).clamp(0.0, 1.0);
            s += (TAU * f * detune * x + idx as f32).sin() * amp * (-decay * x).exp() * env;
        }
        let click = (hash01(n.wrapping_mul(0x9e37_79b9)) * 2.0 - 1.0) * (-90.0 * x).exp() * 0.5;
        s * 0.42 + click * 0.35
    });
    add_voice(buf, t + 0.09, 0.6, -pan * 0.6, |x, n| {
        let env = (1.0 - x / 0.6).clamp(0.0, 1.0);
        let s = (TAU * 3136.0 * x).sin() * 0.16 + (TAU * 7040.0 * x).sin() * 0.08;
        let noise = (hash01(n.wrapping_mul(0x85eb_ca6b)) * 2.0 - 1.0) * 0.25;
        (s + noise * (-18.0 * x).exp()) * env * env
    });
}

fn impact_metal(buf: &mut [f32], t: f32, pan: f32) {
    const PARTIALS: [(f32, f32, f32); 4] = [
        (392.0, 4.2, 0.55),
        (793.0, 5.6, 0.44),
        (1180.0, 7.0, 0.33),
        (1620.0, 9.0, 0.22),
    ];
    add_voice(buf, t, 0.75, pan, |x, n| {
        let mut s = 0.0;
        for (f, decay, amp) in PARTIALS {
            s += (TAU * f * x).sin() * amp * (-decay * x).exp();
        }
        let click = (hash01(n.wrapping_mul(0x7feb_352d)) * 2.0 - 1.0) * (-70.0 * x).exp() * 0.45;
        (s * 0.36 + click) * (1.0 - x / 0.75).clamp(0.0, 1.0)
    });
}

fn impact_cloth(buf: &mut [f32], t: f32, pan: f32) {
    add_voice(buf, t, 0.55, pan, |x, _| {
        let rise = (x / 0.18).clamp(0.0, 1.0);
        let fall = (1.0 - (x - 0.12).max(0.0) / 0.43).clamp(0.0, 1.0);
        let env = rise * fall;
        let flutter = 0.65 + 0.35 * (TAU * 11.0 * x).sin();
        (TAU * 146.0 * x).sin() * 0.42 * env * flutter + (TAU * 220.0 * x).sin() * 0.18 * env
    });
}

fn impact_earth(buf: &mut [f32], t: f32, pan: f32) {
    add_voice(buf, t, 0.55, pan, |x, n| {
        let env = env_decay(x, 0.55);
        let sub = (TAU * (62.0 - 14.0 * x) * x).sin() * 0.72;
        let mut lp = 0.0;
        let _ = &mut lp;
        let grit = (hash01(n.wrapping_mul(0x846c_a68b)) * 2.0 - 1.0) * (-22.0 * x).exp() * 0.35;
        (sub + grit) * env
    });
}

fn impact_stone(buf: &mut [f32], t: f32, pan: f32) {
    add_voice(buf, t, 0.35, pan, |x, n| {
        let env = env_decay(x, 0.35);
        let clack = (TAU * 158.0 * x).sin() * 0.6 + (TAU * 420.0 * x).sin() * 0.25;
        let noise = (hash01(n.wrapping_mul(0x9e37_79b9)) * 2.0 - 1.0) * (-55.0 * x).exp() * 0.4;
        (clack + noise) * env
    });
}

fn impact_cut(buf: &mut [f32], t: f32, pan: f32) {
    add_voice(buf, t, 0.24, pan, |x, n| {
        let env = env_decay(x, 0.24);
        let thump = (TAU * (128.0 - 34.0 * x) * x).sin() * 0.5;
        let crackle = (hash01(n.wrapping_mul(0x7feb_352d)) * 2.0 - 1.0) * (-70.0 * x).exp() * 0.28;
        (thump + crackle) * env
    });
}

fn voice_reinforce(buf: &mut [f32], t: f32, pan: f32) {
    add_voice(buf, t, 0.75, pan, |x, _| {
        let env = (x / 0.05).clamp(0.0, 1.0) * env_decay(x, 0.75);
        let f = 440.0 + 120.0 * (x / 0.75).clamp(0.0, 1.0);
        ((TAU * f * x).sin() * 0.34 + (TAU * f * 1.5 * x).sin() * 0.16) * env
    });
}

fn voice_unit_spawn(buf: &mut [f32], t: f32, pan: f32) {
    add_voice(buf, t, 0.5, pan, |x, _| {
        let env = (x / 0.04).clamp(0.0, 1.0) * env_decay(x, 0.5);
        ((TAU * 880.0 * x).sin() * 0.22 + (TAU * 1320.0 * x).sin() * 0.10) * env
    });
}

fn voice_unit_dissolved(buf: &mut [f32], t: f32, pan: f32) {
    add_voice(buf, t, 0.7, pan, |x, n| {
        let env = (x / 0.05).clamp(0.0, 1.0) * env_decay(x, 0.7);
        let f = 620.0 - 240.0 * (x / 0.7).clamp(0.0, 1.0);
        let tone = (TAU * f * x).sin() * 0.22;
        let air = (hash01(n.wrapping_mul(0x85eb_ca6b)) * 2.0 - 1.0) * 0.08 * env;
        (tone + air) * env
    });
}

fn voice_collapse(buf: &mut [f32], t: f32, pan: f32) {
    add_voice(buf, t, 3.4, pan, |x, n| {
        let attack = (x / 0.18).clamp(0.0, 1.0);
        let decay = (-0.75 * x).exp();
        let env = attack * decay;
        let sub = (TAU * (46.0 - 12.0 * (x / 3.4).clamp(0.0, 1.0)) * x).sin() * 0.85;
        let rumble = (hash01(n.wrapping_mul(0x9e37_79b9)) * 2.0 - 1.0)
            * (0.5 + 0.5 * (TAU * 7.0 * x).sin())
            * 0.5
            * (-0.5 * x).exp();
        (sub + rumble) * env * 0.85
    });
    // Debris clatter grains over the first two seconds.
    for grain in 0..22u32 {
        let offset = hash01(grain.wrapping_mul(0x9e37_79b9) ^ 0x51a7) * 2.1;
        let amp = 0.10 + 0.22 * hash01(grain.wrapping_mul(0x85eb_ca6b) ^ 0x71);
        let f = 260.0 + 520.0 * hash01(grain.wrapping_mul(0x7feb_352d) ^ 0x13);
        let gpan = pan + (hash01(grain ^ 0x33) * 2.0 - 1.0) * 0.35;
        add_voice(buf, t + offset, 0.22, gpan, |x, _| {
            let env = env_decay(x, 0.22);
            ((TAU * f * x).sin() * 0.5 + (TAU * f * 1.8 * x).sin() * 0.25) * env * amp
        });
    }
}

fn voice_refold(buf: &mut [f32], t: f32, pan: f32) {
    add_voice(buf, t, 1.8, pan, |x, n| {
        let attack = (x / 0.45).clamp(0.0, 1.0);
        let release = env_decay(x, 1.8);
        let env = attack * release;
        let swell = (TAU * 220.0 * x).sin() * 0.22
            + (TAU * 330.0 * x).sin() * 0.14
            + (TAU * 440.0 * x).sin() * 0.08;
        let air = (hash01(n.wrapping_mul(0x7feb_352d)) * 2.0 - 1.0) * 0.06;
        (swell + air) * env
    });
}

/// Synthesize the showcase soundtrack as interleaved stereo float samples in
/// `[-1, 1]` for `duration_s` seconds.
pub fn showcase_pcm(events: &[Event], duration_s: f32) -> Vec<f32> {
    let sr = SAMPLE_RATE as f32;
    let frames = (duration_s.max(0.1) * sr).round() as usize;
    let mut buf = vec![0.0f32; frames * 2];

    // Ambient meadow bed: soft wind (one-pole low-passed deterministic noise)
    // under a slow four-chord pad progression and a soft low pulse.
    const CHORDS: [[f32; 4]; 4] = [
        [110.0, 164.81, 220.0, 261.63],
        [87.31, 130.81, 174.61, 220.0],
        [130.81, 196.0, 261.63, 329.63],
        [98.0, 146.83, 196.0, 246.94],
    ];
    let chord_len = (duration_s / 4.0).max(1.0);
    let xfade = 1.5f32.min(chord_len * 0.4);
    let mut n_l = 0.0f32;
    let mut n_r = 0.0f32;
    for i in 0..frames {
        let t = i as f32 / sr;
        let h = mix_u32(i as u32 ^ 0x2468_ace0);
        let wl = hash01(h) * 2.0 - 1.0;
        let wr = hash01(mix_u32(h ^ 0x1357_9bdf)) * 2.0 - 1.0;
        n_l = n_l * 0.992 + wl * 0.008;
        n_r = n_r * 0.992 + wr * 0.008;
        let wind = 0.22 * (0.62 + 0.38 * (TAU * 0.055 * t + 0.4).sin());
        let seg = ((t / chord_len).floor() as usize).min(3);
        let local = t - seg as f32 * chord_len;
        let next = (seg + 1) % 4;
        let blend = if seg < 3 && local > chord_len - xfade {
            let u = ((local - (chord_len - xfade)) / xfade).clamp(0.0, 1.0);
            0.5 - 0.5 * (std::f32::consts::PI * u).cos()
        } else {
            0.0
        };
        let tone = |chord: &[f32; 4], idx: usize| -> f32 {
            let f = chord[idx];
            let amp = if idx == 0 {
                0.032
            } else {
                0.017 + 0.003 * idx as f32
            };
            let vibrato = 1.0 + 0.0018 * (TAU * (0.17 + 0.03 * idx as f32) * t).sin();
            (TAU * f * vibrato * t).sin() * amp
                + (TAU * f * 1.003 * t).sin() * amp * 0.35
                + (TAU * f * 2.0 * t).sin() * amp * 0.10
        };
        let mut pad = 0.0f32;
        for v in 0..4 {
            let a = tone(&CHORDS[seg], v);
            let b = tone(&CHORDS[next], v);
            pad += a * (1.0 - blend) + b * blend;
        }
        let swell = 0.82 + 0.18 * (TAU * 0.04 * t + 0.5).sin();
        let shimmer = 0.004 * (TAU * 440.0 * t + (TAU * 0.08 * t).sin()).sin()
            * (0.5 + 0.5 * (TAU * 0.095 * t).sin());
        // Soft low pulse gives rhythm from the first beat through the collapse,
        // then drops out for the re-enfolded tableau.
        let pulse = if t > 1.6 && t < 19.8 {
            let beat = 0.75f32;
            let ph = (t % beat) / beat;
            let env = (-9.0 * ph).exp() * (1.0 - ph).clamp(0.0, 1.0);
            (TAU * (56.0 - 16.0 * ph) * (ph * beat)).sin() * 0.055 * env
        } else {
            0.0
        };
        buf[i * 2] = n_l * wind * 5.0 + pad * swell + shimmer + pulse;
        buf[i * 2 + 1] = n_r * wind * 5.0 + pad * 0.97 * swell - shimmer * 0.6 + pulse;
    }

    // Event voices on the one tick timeline.
    for event in events {
        match event {
            Event::Cut { tick, min, max } => {
                let t = *tick as f32 * crate::sim::SIM_DT;
                let x = 0.25 * (min[0] + max[0]);
                impact_cut(&mut buf, t, pan_of([x, 0.0, 0.0]));
            }
            Event::PropBroken {
                tick, role, pos, ..
            } => {
                let t = *tick as f32 * crate::sim::SIM_DT;
                let pan = pan_of(*pos);
                match role {
                    MemberRole::Window => impact_glass(&mut buf, t, pan),
                    MemberRole::Gate => impact_metal(&mut buf, t, pan),
                    MemberRole::Banner => impact_cloth(&mut buf, t, pan),
                    MemberRole::Earth => impact_earth(&mut buf, t, pan),
                    _ => impact_stone(&mut buf, t, pan),
                }
            }
            Event::Collapse { tick, hinge, .. } => {
                let t = *tick as f32 * crate::sim::SIM_DT;
                voice_collapse(&mut buf, t, pan_of(*hinge));
            }
            Event::Reinforce { tick, min, max, .. } => {
                let t = *tick as f32 * crate::sim::SIM_DT;
                let x = 0.5 * (min[0] + max[0]);
                voice_reinforce(&mut buf, t, pan_of([x, 0.0, 0.0]) * 0.7);
            }
            Event::UnitSpawn { tick, pos, .. } => {
                let t = *tick as f32 * crate::sim::SIM_DT;
                voice_unit_spawn(&mut buf, t, pan_of(*pos));
            }
            Event::UnitDissolved { tick, pos, .. } => {
                let t = *tick as f32 * crate::sim::SIM_DT;
                voice_unit_dissolved(&mut buf, t, pan_of(*pos));
            }
            Event::Refold { tick, .. } => {
                let t = *tick as f32 * crate::sim::SIM_DT;
                voice_refold(&mut buf, t, 0.0);
            }
            _ => {}
        }
    }

    // Shared master: fades, soft limiter, peak normalisation.
    let fade_in = 0.6f32;
    let fade_out = 1.3f32;
    let mut peak = 0.0f32;
    for i in 0..frames {
        let t = i as f32 / sr;
        let fi = (t / fade_in).clamp(0.0, 1.0);
        let fo = ((duration_s - t) / fade_out).clamp(0.0, 1.0);
        let env = fi * fo;
        for c in 0..2 {
            let x = (buf[i * 2 + c] * 1.15).tanh() * env;
            buf[i * 2 + c] = x;
            peak = peak.max(x.abs());
        }
    }
    if peak > 0.74 {
        let scale = 0.74 / peak;
        for sample in &mut buf {
            *sample *= scale;
        }
    }
    buf
}

/// Encode interleaved stereo float samples as a 16-bit PCM WAV file.
pub fn wav_bytes(pcm: &[f32]) -> Vec<u8> {
    let data_len = (pcm.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&2u16.to_le_bytes()); // stereo
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &sample in pcm {
        let v = (sample.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

pub fn write_wav(path: &Path, pcm: &[f32]) -> Result<(), String> {
    std::fs::write(path, wav_bytes(pcm))
        .map_err(|e| format!("write soundtrack {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seed::Faction;

    #[test]
    fn showcase_soundtrack_is_deterministic_bounded_and_audible() {
        let events = vec![
            Event::PropBroken {
                tick: 60,
                member: 3,
                role: MemberRole::Window,
                pos: [-14.0, 2.0, -3.04],
                shards: 6,
            },
            Event::PropBroken {
                tick: 100,
                member: 5,
                role: MemberRole::Gate,
                pos: [-11.5, 0.9, 0.0],
                shards: 4,
            },
            Event::Collapse {
                tick: 240,
                faction: Faction::Cobalt,
                hinge: [14.0, 2.0, 0.0],
                tilt: [0.0, 0.0, -1.0],
            },
            Event::Refold {
                tick: 420,
                faction: Faction::Cobalt,
                rubble: 10,
                residual_rubble: 10,
                wakes: 1,
                refolds: 1,
            },
        ];
        let duration = 5.0f32;
        let a = showcase_pcm(&events, duration);
        let b = showcase_pcm(&events, duration);
        assert_eq!(a, b, "soundtrack synthesis must be deterministic");
        assert_eq!(a.len(), (duration * SAMPLE_RATE as f32).round() as usize * 2);
        assert!(a.iter().all(|v| v.is_finite() && v.abs() <= 0.95));
        let peak = a.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let rms = (a.iter().map(|v| v * v).sum::<f32>() / a.len() as f32).sqrt();
        assert!(peak > 0.15, "peak too quiet: {peak}");
        assert!(rms > 0.01, "rms too quiet: {rms}");
        let wav = wav_bytes(&a);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(wav.len(), 44 + a.len() * 2);
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), SAMPLE_RATE);
    }
}
