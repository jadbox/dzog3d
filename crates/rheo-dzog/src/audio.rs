//! Isolated field-probe audio and global spectrum (T4.4).
//!
//! The probe turns field density/phase-rate frames into a 48 kHz stereo
//! material voice. The stream starts silent and only synthesizes from the
//! field: no source audio is read or stolen. `is_mp4_ready` checks the
//! 48 kHz stereo PCM contract that the muxer consumes.
//!
//! Material pitch is a declared mapping from the material's specific stiffness
//! `bulk_modulus / density`, normalized so stone (120/2) is 220 Hz. Damping
//! moves energy from the tone into the transient noise. This is a signal
//! reference, not an acoustic measurement.

use crate::continuum::MaterialRecord;
use crate::provenance::Origin;

pub const SAMPLE_RATE: u32 = 48_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaterialVoice {
    pub pitch_hz: f32,
    pub tone_mix: f32,
    pub noise_mix: f32,
}

impl MaterialVoice {
    pub fn from_material(material: &MaterialRecord) -> Result<Self, String> {
        if !material.density.is_finite() || material.density <= 0.0 {
            return Err("material density must be positive and finite".into());
        }
        if !material.bulk_modulus.is_finite() || material.bulk_modulus <= 0.0 {
            return Err("material bulk modulus must be positive and finite".into());
        }
        if !material.damping.is_finite() || material.damping < 0.0 {
            return Err("material damping must be finite and non-negative".into());
        }
        let specific_stiffness = material.bulk_modulus / material.density;
        let pitch_hz = (220.0 * specific_stiffness / 60.0).clamp(30.0, 2000.0);
        let damping = material.damping.clamp(0.0, 1.0);
        Ok(Self {
            pitch_hz,
            tone_mix: 1.0 - 0.5 * damping,
            noise_mix: 0.5 * damping,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProbeInput {
    pub density: f32,
    /// Frequency offset in Hz from the field phase rate.
    pub phase_rate: f32,
    pub provenance: Origin,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldProbe {
    pub voice: MaterialVoice,
    phase: f32,
    envelope: f32,
    previous_density: f32,
    noise_state: u32,
}

impl FieldProbe {
    pub fn new(voice: MaterialVoice) -> Self {
        Self {
            voice,
            phase: 0.0,
            envelope: 0.0,
            previous_density: 0.0,
            noise_state: 0x9e37_79b9,
        }
    }

    /// Synthesize one stereo frame. Unknown/unsupported input decays to silence.
    pub fn push(&mut self, input: ProbeInput, dt: f32) -> Result<[f32; 2], String> {
        if !input.density.is_finite() || input.density < 0.0 {
            return Err("probe density must be finite and non-negative".into());
        }
        if !input.phase_rate.is_finite() {
            return Err("probe phase rate must be finite".into());
        }
        if !dt.is_finite() || dt <= 0.0 {
            return Err("probe dt must be positive and finite".into());
        }
        let supported = !matches!(input.provenance, Origin::Unknown | Origin::Unsupported);
        let target = if supported {
            input.density.min(1.0)
        } else {
            0.0
        };
        let coefficient = if target > self.envelope {
            0.005
        } else {
            0.0004
        };
        self.envelope += (target - self.envelope) * coefficient;
        let pitch =
            (self.voice.pitch_hz * (1.0 + 0.05 * input.phase_rate.clamp(-4.0, 4.0))).max(1.0);
        self.phase =
            (self.phase + std::f32::consts::TAU * pitch * dt).rem_euclid(std::f32::consts::TAU);
        let transient = (input.density - self.previous_density).abs().min(1.0);
        self.previous_density = input.density;
        self.noise_state = self
            .noise_state
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        let noise = (self.noise_state >> 8) as f32 / 8_388_608.0 - 1.0;
        let tone = self.phase.sin();
        let left =
            self.envelope * (self.voice.tone_mix * tone + self.voice.noise_mix * transient * noise);
        let right = self.envelope
            * (self.voice.tone_mix * (self.phase + 0.15).sin()
                + self.voice.noise_mix * transient * -noise);
        Ok([left.clamp(-1.0, 1.0), right.clamp(-1.0, 1.0)])
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AudioStream {
    pub sample_rate: u32,
    pub channels: u16,
    pub frames: Vec<[f32; 2]>,
    pub probe: FieldProbe,
}

impl AudioStream {
    pub fn new(voice: MaterialVoice) -> Self {
        Self {
            sample_rate: SAMPLE_RATE,
            channels: 2,
            frames: Vec::new(),
            probe: FieldProbe::new(voice),
        }
    }

    /// Append a silent interval without advancing the voice.
    pub fn push_silence(&mut self, frames: usize) {
        self.frames.extend(std::iter::repeat_n([0.0, 0.0], frames));
    }

    pub fn push(&mut self, input: ProbeInput) -> Result<(), String> {
        let dt = 1.0 / f64::from(self.sample_rate) as f32;
        let frame = self.probe.push(input, dt)?;
        self.frames.push(frame);
        Ok(())
    }

    pub fn peak(&self) -> f32 {
        self.frames
            .iter()
            .map(|frame| frame[0].abs().max(frame[1].abs()))
            .fold(0.0, f32::max)
    }

    /// 48 kHz stereo, finite, bounded, and therefore muxer-ready PCM.
    pub fn is_mp4_ready(&self) -> bool {
        self.sample_rate == SAMPLE_RATE
            && self.channels == 2
            && self.frames.iter().all(|frame| {
                frame
                    .iter()
                    .all(|value| value.is_finite() && value.abs() <= 1.0)
            })
    }

    pub fn interleaved_i16(&self) -> Vec<i16> {
        self.frames
            .iter()
            .flat_map(|frame| {
                frame
                    .iter()
                    .map(|value| (value.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16)
            })
            .collect()
    }

    /// Global spectrum over the trailing `window` frames.
    pub fn spectrum(&self, window: usize) -> Result<Spectrum, String> {
        if window < 2 {
            return Err("spectrum window must be at least 2 frames".into());
        }
        let start = self.frames.len().saturating_sub(window);
        let mono: Vec<f32> = self.frames[start..]
            .iter()
            .map(|frame| 0.5 * (frame[0] + frame[1]))
            .collect();
        spectrum(&mono, self.sample_rate)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spectrum {
    pub sample_rate: u32,
    /// Magnitude bins from DC to Nyquist, normalized so a unit sine peaks near 1.
    pub bins: Vec<f32>,
}

impl Spectrum {
    pub fn bin_hz(&self) -> f32 {
        self.sample_rate as f32 / (2.0 * self.bins.len() as f32)
    }

    pub fn peak_hz(&self) -> Option<f32> {
        self.bins
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.total_cmp(b))
            .map(|(index, _)| index as f32 * self.bin_hz())
    }

    pub fn band_energy(&self, low_hz: f32, high_hz: f32) -> f32 {
        let bin = self.bin_hz();
        self.bins
            .iter()
            .enumerate()
            .filter(|(index, _)| {
                let frequency = *index as f32 * bin;
                frequency >= low_hz && frequency < high_hz
            })
            .map(|(_, value)| value * value)
            .sum()
    }
}

#[derive(Clone, Copy)]
struct Complex {
    re: f32,
    im: f32,
}

fn fft(buffer: &mut [Complex]) {
    let count = buffer.len();
    let mut reversed = 0usize;
    for index in 1..count {
        let mut bit = count >> 1;
        while reversed & bit != 0 {
            reversed ^= bit;
            bit >>= 1;
        }
        reversed ^= bit;
        if index < reversed {
            buffer.swap(index, reversed);
        }
    }
    let mut length = 2;
    while length <= count {
        let angle = -std::f32::consts::TAU / length as f32;
        let root = Complex {
            re: angle.cos(),
            im: angle.sin(),
        };
        for start in (0..count).step_by(length) {
            let mut twiddle = Complex { re: 1.0, im: 0.0 };
            for offset in 0..length / 2 {
                let even = buffer[start + offset];
                let odd = buffer[start + offset + length / 2];
                let product = Complex {
                    re: odd.re * twiddle.re - odd.im * twiddle.im,
                    im: odd.re * twiddle.im + odd.im * twiddle.re,
                };
                buffer[start + offset] = Complex {
                    re: even.re + product.re,
                    im: even.im + product.im,
                };
                buffer[start + offset + length / 2] = Complex {
                    re: even.re - product.re,
                    im: even.im - product.im,
                };
                twiddle = Complex {
                    re: twiddle.re * root.re - twiddle.im * root.im,
                    im: twiddle.re * root.im + twiddle.im * root.re,
                };
            }
        }
        length <<= 1;
    }
}

/// Hann-windowed magnitude spectrum of a mono signal.
pub fn spectrum(samples: &[f32], sample_rate: u32) -> Result<Spectrum, String> {
    if samples.len() < 2 {
        return Err("spectrum needs at least two samples".into());
    }
    if sample_rate == 0 {
        return Err("spectrum sample rate must be non-zero".into());
    }
    if samples.iter().any(|value| !value.is_finite()) {
        return Err("spectrum input contains a non-finite value".into());
    }
    let count = samples.len().next_power_of_two().min(1 << 20);
    let mut buffer = vec![Complex { re: 0.0, im: 0.0 }; count];
    let scale = std::f32::consts::TAU / (samples.len() as f32 - 1.0);
    for (index, sample) in samples.iter().enumerate().take(count) {
        let window = 0.5 - 0.5 * (scale * index as f32).cos();
        buffer[index].re = sample * window;
    }
    fft(&mut buffer);
    let magnitude_scale = 0.5 * count as f32;
    let bins = buffer[..count / 2]
        .iter()
        .map(|value| (value.re * value.re + value.im * value.im).sqrt() / magnitude_scale)
        .collect();
    Ok(Spectrum { sample_rate, bins })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn material(class: &str, density: f32, bulk_modulus: f32, damping: f32) -> MaterialRecord {
        MaterialRecord {
            class: class.into(),
            density,
            bulk_modulus,
            damping,
            cohesion: 1.0,
            provenance: Origin::Observed,
        }
    }

    fn stone() -> MaterialRecord {
        material("stone", 2.0, 120.0, 0.8)
    }

    fn stream() -> AudioStream {
        AudioStream::new(MaterialVoice::from_material(&stone()).unwrap())
    }

    #[test]
    fn material_pitch_orders_by_specific_stiffness() {
        let stone = MaterialVoice::from_material(&material("stone", 2.0, 120.0, 0.2)).unwrap();
        let wood = MaterialVoice::from_material(&material("wood", 0.6, 40.0, 0.4)).unwrap();
        let steel = MaterialVoice::from_material(&material("steel", 7.8, 160.0, 0.1)).unwrap();
        assert!((stone.pitch_hz - 220.0).abs() < 1.0e-4);
        assert!(wood.pitch_hz > stone.pitch_hz);
        assert!(steel.pitch_hz < stone.pitch_hz);
        assert!(
            stone.tone_mix > wood.tone_mix,
            "more damping means more noise"
        );
    }

    #[test]
    fn silent_first_stream_is_zero_and_mux_ready() {
        let mut stream = stream();
        stream.push_silence(480);
        assert!(stream.frames.iter().all(|frame| *frame == [0.0, 0.0]));
        assert_eq!(stream.peak(), 0.0);
        assert!(stream.is_mp4_ready());
        assert_eq!(stream.interleaved_i16().len(), 960);
        assert!(stream.interleaved_i16().iter().all(|sample| *sample == 0));
    }

    #[test]
    fn probe_stays_bounded_and_finite() {
        let mut stream = stream();
        for index in 0..4_800 {
            stream
                .push(ProbeInput {
                    density: 0.8,
                    phase_rate: if index % 2 == 0 { 1.0 } else { -1.0 },
                    provenance: Origin::Inferred,
                })
                .unwrap();
        }
        assert!(stream.is_mp4_ready());
        assert!(stream.peak() <= 1.0);
        assert!(stream.peak() > 0.05);
        assert!(
            stream
                .frames
                .iter()
                .all(|frame| frame.iter().all(|value| value.is_finite()))
        );
    }

    #[test]
    fn unknown_source_is_not_invented() {
        let mut stream = stream();
        for _ in 0..4_800 {
            stream
                .push(ProbeInput {
                    density: 0.9,
                    phase_rate: 0.0,
                    provenance: Origin::Unknown,
                })
                .unwrap();
        }
        assert_eq!(stream.peak(), 0.0, "unsupported input must stay silent");
    }

    #[test]
    fn steady_probe_spectrum_peaks_at_the_material_pitch() {
        let mut stream = stream();
        for _ in 0..9_600 {
            stream
                .push(ProbeInput {
                    density: 0.8,
                    phase_rate: 0.0,
                    provenance: Origin::Inferred,
                })
                .unwrap();
        }
        let spectrum = stream.spectrum(8_192).unwrap();
        let peak = spectrum.peak_hz().unwrap();
        assert!(
            (peak - stream.probe.voice.pitch_hz).abs() < 15.0,
            "peak {peak} Hz vs pitch {} Hz",
            stream.probe.voice.pitch_hz
        );
        assert!(spectrum.band_energy(150.0, 300.0) > spectrum.band_energy(1_000.0, 2_000.0));
    }

    #[test]
    fn spectrum_finds_a_pure_tone_bin() {
        let samples: Vec<f32> = (0..4_800)
            .map(|index| (std::f32::consts::TAU * 1_000.0 * index as f32 / 48_000.0).sin())
            .collect();
        let spectrum = spectrum(&samples, 48_000).unwrap();
        let peak = spectrum.peak_hz().unwrap();
        assert!((peak - 1_000.0).abs() < spectrum.bin_hz());
        assert!(spectrum.bins.iter().all(|value| value.is_finite()));
    }

    #[test]
    fn synthesis_and_spectrum_stay_under_budget() {
        let voice = MaterialVoice::from_material(&stone()).unwrap();
        let mut samples = Vec::with_capacity(20);
        for _ in 0..20 {
            let start = std::time::Instant::now();
            let mut stream = AudioStream::new(voice);
            for _ in 0..4_800 {
                stream
                    .push(ProbeInput {
                        density: 0.8,
                        phase_rate: 0.0,
                        provenance: Origin::Inferred,
                    })
                    .unwrap();
            }
            let spectrum = stream.spectrum(4_096).unwrap();
            std::hint::black_box(&spectrum);
            samples.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        samples.sort_by(f64::total_cmp);
        let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
        assert!(p95 < 15.0, "0.1 s audio+spectrum p95 {p95:.3} ms");
    }

    #[test]
    fn invalid_audio_inputs_are_refused() {
        assert!(MaterialVoice::from_material(&material("bad", 0.0, 120.0, 0.1)).is_err());
        assert!(MaterialVoice::from_material(&material("bad", 2.0, 0.0, 0.1)).is_err());
        assert!(MaterialVoice::from_material(&material("bad", 2.0, 120.0, -1.0)).is_err());
        let mut probe = FieldProbe::new(MaterialVoice::from_material(&stone()).unwrap());
        assert!(
            probe
                .push(
                    ProbeInput {
                        density: f32::NAN,
                        phase_rate: 0.0,
                        provenance: Origin::Inferred,
                    },
                    1.0 / 48_000.0,
                )
                .is_err()
        );
        assert!(
            probe
                .push(
                    ProbeInput {
                        density: 0.5,
                        phase_rate: 0.0,
                        provenance: Origin::Inferred,
                    },
                    0.0,
                )
                .is_err()
        );
        assert!(spectrum(&[], 48_000).is_err());
        assert!(spectrum(&[0.0], 48_000).is_err());
        assert!(spectrum(&[f32::NAN, 0.0], 48_000).is_err());
    }
}
