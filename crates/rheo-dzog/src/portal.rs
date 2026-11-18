//! Isolated portal transport and sector reverb (T4.1).
//!
//! Two rooms carry their own RT60 and optional low modes. A portal couples the
//! source sector into the listener sector with a smooth door transmission
//! `smoothstep(openness) * aperture * (1 - loss)` and an acoustic delay. The
//! coupled IR is a double-exponential envelope over the listener modes, scaled
//! by the portal transmission; a closed door produces silence, not a pop.
//!
//! RT60 is measured from the Schroeder backward energy integral, so the tests
//! check the rendered IR rather than the declared number.

use serde::{Deserialize, Serialize};

/// Optional low-mode coloration for a sector.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReverbMode {
    pub frequency: f32,
    pub amplitude: f32,
}

/// One sector's reverb: RT60 plus optional modes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SectorReverb {
    pub room: u32,
    pub rt60: f32,
    pub modes: Vec<ReverbMode>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PortalState {
    pub portal: u32,
    /// 0 closed, 1 fully open.
    pub openness: f32,
    /// Aperture area factor in `0..=1`.
    pub aperture: f32,
    /// Extra transmission loss in `0..=1`.
    pub loss: f32,
    /// Portal distance in metres; the delay is `distance / 343`.
    pub distance: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TwoRoomTransport {
    pub source: SectorReverb,
    pub listener: SectorReverb,
    pub portal: PortalState,
    pub sample_rate: f64,
    pub seconds: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoomResponse {
    pub ir: Vec<f64>,
    pub rt60: Option<f32>,
    pub energy: f64,
    pub hash: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PortalResponse {
    pub ir: Vec<f64>,
    pub rt60: Option<f32>,
    pub transmission: f32,
    pub energy: f64,
    pub delay_samples: usize,
    pub hash: u64,
}

const LN_1000: f64 = 6.907_755_278_982_137;
const SPEED_OF_SOUND: f64 = 343.0;

fn validate_room(room: &SectorReverb) -> Result<(), String> {
    if !room.rt60.is_finite() || room.rt60 <= 0.0 {
        return Err(format!(
            "room {} RT60 must be positive and finite",
            room.room
        ));
    }
    for mode in &room.modes {
        if !mode.frequency.is_finite()
            || mode.frequency < 0.0
            || !mode.amplitude.is_finite()
            || mode.amplitude < 0.0
        {
            return Err(format!("room {} mode is invalid", room.room));
        }
    }
    Ok(())
}

fn frame_length(sample_rate: f64, seconds: f64) -> Result<usize, String> {
    if !sample_rate.is_finite() || sample_rate <= 0.0 {
        return Err("sample rate must be positive and finite".into());
    }
    if !seconds.is_finite() || seconds <= 0.0 {
        return Err("response seconds must be positive and finite".into());
    }
    let length = (sample_rate * seconds).ceil() as usize;
    if !(2..=10_000_000).contains(&length) {
        return Err(format!(
            "response length {length} is outside 2..=10,000,000"
        ));
    }
    Ok(length)
}

fn carrier(modes: &[ReverbMode], time: f64) -> f64 {
    if modes.is_empty() {
        return 1.0;
    }
    let total: f64 = modes.iter().map(|mode| f64::from(mode.amplitude)).sum();
    if total <= 0.0 {
        return 1.0;
    }
    modes
        .iter()
        .map(|mode| {
            f64::from(mode.amplitude)
                * (std::f64::consts::TAU * f64::from(mode.frequency) * time).cos()
        })
        .sum::<f64>()
        / total
}

fn normalized_room_ir(room: &SectorReverb, sample_rate: f64, length: usize) -> Vec<f64> {
    let tau = f64::from(room.rt60) / LN_1000;
    let mut ir: Vec<f64> = (0..length)
        .map(|index| {
            let time = index as f64 / sample_rate;
            (-time / tau).exp() * carrier(&room.modes, time)
        })
        .collect();
    normalize_peak(&mut ir);
    ir
}

fn normalize_peak(ir: &mut [f64]) {
    let peak = ir.iter().fold(0.0f64, |peak, value| peak.max(value.abs()));
    if peak > 0.0 {
        for value in ir {
            *value /= peak;
        }
    }
}

/// Schroeder RT60 estimate over the -5..-25 dB range.
pub fn measure_rt60(ir: &[f64], sample_rate: f64) -> Option<f32> {
    if ir.len() < 2 || !sample_rate.is_finite() || sample_rate <= 0.0 {
        return None;
    }
    let total: f64 = ir.iter().map(|value| value * value).sum();
    if total <= 1.0e-30 || !total.is_finite() {
        return None;
    }
    let mut energy = 0.0f64;
    let mut curve = vec![0.0f64; ir.len()];
    for index in (0..ir.len()).rev() {
        energy += ir[index] * ir[index];
        curve[index] = 10.0 * (energy / total).log10();
    }
    let start = curve.iter().position(|db| *db <= -5.0)?;
    let end = curve.iter().rposition(|db| *db >= -25.0)?;
    if end <= start + 1 {
        return None;
    }
    let count = (end - start) as f64;
    let mean_x = (start..=end)
        .map(|index| index as f64 / sample_rate)
        .sum::<f64>()
        / count;
    let mean_y = curve[start..=end].iter().sum::<f64>() / count;
    let mut numerator = 0.0;
    let mut denominator = 0.0;
    for (offset, db) in curve[start..=end].iter().enumerate() {
        let x = (start + offset) as f64 / sample_rate;
        numerator += (x - mean_x) * (db - mean_y);
        denominator += (x - mean_x) * (x - mean_x);
    }
    if denominator <= 0.0 {
        return None;
    }
    let slope = numerator / denominator;
    if !slope.is_finite() || slope >= 0.0 {
        return None;
    }
    let rt60 = (-60.0 / slope) as f32;
    (rt60.is_finite() && rt60 > 0.0).then_some(rt60)
}

fn fnv_f64(hash: &mut u64, value: f64) {
    for byte in value.to_bits().to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x100_0000_01b3);
    }
}

fn response_hash(ir: &[f64], scale: f64, delay: usize) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in (ir.len() as u64).to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    fnv_f64(&mut hash, scale);
    for byte in (delay as u64).to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    for value in ir {
        fnv_f64(&mut hash, *value);
    }
    hash
}

impl SectorReverb {
    /// Render this sector's own IR and measure its RT60.
    pub fn assemble(&self, sample_rate: f64, seconds: f64) -> Result<RoomResponse, String> {
        validate_room(self)?;
        let length = frame_length(sample_rate, seconds)?;
        let ir = normalized_room_ir(self, sample_rate, length);
        let energy = ir.iter().map(|value| value * value).sum();
        let hash = response_hash(&ir, 1.0, 0);
        Ok(RoomResponse {
            rt60: measure_rt60(&ir, sample_rate),
            ir,
            energy,
            hash,
        })
    }
}

impl PortalState {
    pub fn transmission(&self) -> f32 {
        let open = self.openness.clamp(0.0, 1.0);
        let smooth = open * open * (3.0 - 2.0 * open);
        smooth * self.aperture.clamp(0.0, 1.0) * (1.0 - self.loss.clamp(0.0, 1.0))
    }
}

impl TwoRoomTransport {
    /// Render the coupled two-room IR at the listener.
    pub fn assemble(&self) -> Result<PortalResponse, String> {
        validate_room(&self.source)?;
        validate_room(&self.listener)?;
        if !self.portal.openness.is_finite()
            || !self.portal.aperture.is_finite()
            || !self.portal.loss.is_finite()
            || !self.portal.distance.is_finite()
            || self.portal.openness < 0.0
            || self.portal.openness > 1.0
            || self.portal.aperture < 0.0
            || self.portal.aperture > 1.0
            || self.portal.loss < 0.0
            || self.portal.loss > 1.0
            || self.portal.distance < 0.0
        {
            return Err("portal openness/aperture/loss/distance is invalid".into());
        }
        let length = frame_length(self.sample_rate, self.seconds)?;
        let delay =
            (f64::from(self.portal.distance) / SPEED_OF_SOUND * self.sample_rate).round() as usize;
        let transmission = self.portal.transmission();
        if transmission == 0.0 || delay >= length {
            return Ok(PortalResponse {
                ir: vec![0.0; length],
                rt60: None,
                transmission,
                energy: 0.0,
                delay_samples: delay.min(length),
                hash: response_hash(&[], f64::from(transmission), delay),
            });
        }
        let tau_source = f64::from(self.source.rt60) / LN_1000;
        let tau_listener = f64::from(self.listener.rt60) / LN_1000;
        let mut envelope = vec![0.0f64; length];
        let mut peak = 0.0f64;
        for (index, value) in envelope.iter_mut().enumerate() {
            let time = index as f64 / self.sample_rate;
            let decay = if (tau_source - tau_listener).abs() <= 1.0e-9 {
                time / tau_source * (-time / tau_source).exp()
            } else {
                ((-time / tau_source).exp() - (-time / tau_listener).exp()).abs()
            };
            *value = decay;
            peak = peak.max(decay);
        }
        if peak <= 0.0 {
            return Err("coupled envelope is degenerate".into());
        }
        let mut ir = vec![0.0f64; length];
        for index in 0..(length - delay) {
            let time = index as f64 / self.sample_rate;
            ir[delay + index] = f64::from(transmission)
                * (envelope[index] / peak)
                * carrier(&self.listener.modes, time);
        }
        let energy = ir.iter().map(|value| value * value).sum();
        let hash = response_hash(&ir, f64::from(transmission), delay);
        Ok(PortalResponse {
            rt60: measure_rt60(&ir, self.sample_rate),
            ir,
            transmission,
            energy,
            delay_samples: delay,
            hash,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mode(frequency: f32, amplitude: f32) -> ReverbMode {
        ReverbMode {
            frequency,
            amplitude,
        }
    }

    fn room(room: u32, rt60: f32) -> SectorReverb {
        SectorReverb {
            room,
            rt60,
            modes: vec![mode(80.0, 1.0), mode(160.0, 0.5), mode(320.0, 0.25)],
        }
    }

    fn transport(openness: f32) -> TwoRoomTransport {
        TwoRoomTransport {
            source: room(0, 0.3),
            listener: room(1, 0.6),
            portal: PortalState {
                portal: 10,
                openness,
                aperture: 1.0,
                loss: 0.0,
                distance: 10.0,
            },
            sample_rate: 16_000.0,
            seconds: 0.5,
        }
    }

    #[test]
    fn sector_rt60_matches_the_declared_value() {
        for rt60 in [0.3, 0.8, 1.6] {
            let response = room(0, rt60).assemble(16_000.0, 1.0).unwrap();
            let measured = response.rt60.expect("RT60 must be measurable");
            assert!(
                (measured - rt60).abs() < 0.1 * rt60,
                "declared {rt60}, measured {measured}"
            );
        }
    }

    #[test]
    fn closed_door_is_silent_and_open_door_has_a_tail() {
        let closed = transport(0.0).assemble().unwrap();
        assert_eq!(closed.energy, 0.0);
        assert!(closed.rt60.is_none());
        assert!(closed.ir.iter().all(|value| *value == 0.0));

        let open = transport(1.0).assemble().unwrap();
        assert!(open.energy > 0.0);
        let measured = open.rt60.expect("open door must have a tail");
        assert!(
            (measured - 0.6).abs() < 0.06,
            "the slower listener room should dominate: {measured}"
        );
        assert!(
            open.ir[..open.delay_samples]
                .iter()
                .all(|value| *value == 0.0)
        );
        assert!(
            open.ir[open.delay_samples..]
                .iter()
                .any(|value| *value != 0.0)
        );
    }

    #[test]
    fn door_energy_is_monotonic_and_continuous() {
        let scale = transport(1.0).assemble().unwrap().energy;
        let mut previous = 0.0;
        for openness in [0.0, 1.0e-3, 1.0e-2, 0.1, 0.25, 0.5, 0.75, 0.9, 0.99, 1.0] {
            let response = transport(openness).assemble().unwrap();
            assert!(response.energy >= previous);
            previous = response.energy;
        }
        let near = transport(1.0e-3).assemble().unwrap().energy / scale;
        assert!(near < 1.0e-8, "closed-door limit leaks {near}");
        let half = transport(0.5).assemble().unwrap();
        let nearby = transport(0.501).assemble().unwrap();
        let relative = (nearby.energy - half.energy).abs() / half.energy;
        assert!(relative < 0.02, "door step jumps {relative}");
        let sample_delta = half
            .ir
            .iter()
            .zip(&nearby.ir)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f64, f64::max);
        assert!(sample_delta < 0.02, "door step clicks {sample_delta}");
    }

    #[test]
    fn portal_delay_moves_the_first_arrival() {
        let mut transport = transport(1.0);
        transport.portal.distance = 34.3;
        let response = transport.assemble().unwrap();
        assert!(response.delay_samples >= 1599 && response.delay_samples <= 1601);
        assert!(
            response.ir[..response.delay_samples]
                .iter()
                .all(|value| *value == 0.0)
        );
        assert!(
            response.ir[response.delay_samples..]
                .iter()
                .any(|value| *value != 0.0)
        );
    }

    #[test]
    fn assembly_is_deterministic_and_bounded() {
        let a = transport(0.5).assemble().unwrap();
        let b = transport(0.5).assemble().unwrap();
        assert_eq!(a, b);
        assert_ne!(a.hash, 0);
        let mut baseline = 0.0f64;
        for _ in 0..30 {
            let start = std::time::Instant::now();
            let response = transport(0.5).assemble().unwrap();
            baseline = baseline.max(start.elapsed().as_secs_f64() * 1000.0);
            assert!(response.energy.is_finite());
        }
        assert!(baseline < 5.0, "portal assembly p100 {baseline:.3} ms");
    }

    #[test]
    fn invalid_transport_inputs_are_refused() {
        let mut bad = transport(0.5);
        bad.sample_rate = 0.0;
        assert!(bad.assemble().is_err());
        let mut bad = transport(0.5);
        bad.listener.rt60 = 0.0;
        assert!(bad.assemble().is_err());
        let mut bad = transport(0.5);
        bad.portal.openness = 1.5;
        assert!(bad.assemble().is_err());
        let mut bad = transport(0.5);
        bad.portal.aperture = f32::NAN;
        assert!(bad.assemble().is_err());
        let mut bad = transport(0.5);
        bad.portal.distance = -1.0;
        assert!(bad.assemble().is_err());
        assert!(room(0, 0.5).assemble(16_000.0, 0.0).is_err());
        assert!(measure_rt60(&[0.0; 8], 16_000.0).is_none());
    }
}
