//! Original procedural soundscape: no external tracks, samples, assets or
//! simulation randomness. Pure PCM generation is testable without a device.
use std::f32::consts::TAU;
pub const SAMPLE_RATE: u32 = 22_050;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Ambient,
    Command,
    Crisis,
    Collapse,
    Conclusion,
}
impl Sound {
    pub fn frames(self) -> usize {
        SAMPLE_RATE as usize
            * match self {
                Self::Ambient => 16,
                Self::Command => 1,
                Self::Crisis => 2,
                Self::Collapse => 2,
                Self::Conclusion => 3,
            }
    }
    pub fn pcm(self) -> Vec<i16> {
        let count = self.frames();
        (0..count)
            .map(|i| {
                let t = i as f32 / SAMPLE_RATE as f32;
                let end = count as f32 / SAMPLE_RATE as f32;
                let p = t / end;
                let envelope = (t / 0.035).clamp(0., 1.) * ((end - t) / 0.22).clamp(0., 1.);
                let osc = |hz: f32| (TAU * hz * t).sin();
                let value = match self {
                    // Integer cycles over the loop give a seamless periodic bed.
                    // Slow cyclic amplitude modulation moves between four original tones.
                    Self::Ambient => {
                        let swell = 0.55 + 0.25 * (TAU * p).sin() + 0.12 * (TAU * 2. * p).cos();
                        let second = 0.55 + 0.35 * (TAU * p + 1.7).sin();
                        let pulse = (TAU * 8. * p).sin().powi(4);
                        (osc(55.) * 0.28 + osc(82.375) * 0.16 + osc(110.) * 0.12) * swell
                            + (osc(164.75) * 0.08 + osc(220.0) * 0.045) * second
                            + osc(329.625) * pulse * 0.028
                    }
                    Self::Command => {
                        envelope * (-t * 8.).exp() * (osc(660.) * 0.22 + osc(990.) * 0.13)
                    }
                    Self::Crisis => {
                        envelope
                            * (0.35 + 0.65 * (TAU * 2. * t).sin().abs())
                            * (osc(220.) * 0.18 + osc(233.0) * 0.14 + osc(440.) * 0.08)
                    }
                    Self::Collapse => {
                        let sweep = (TAU * (96. * t - 17. * t * t)).sin();
                        let noise = hash(i as u32) as f32 / u32::MAX as f32 * 2. - 1.;
                        envelope * (-t * 1.6).exp() * (sweep * 0.35 + noise * 0.12)
                    }
                    Self::Conclusion => {
                        envelope
                            * (-t * 0.72).exp()
                            * (osc(130.8125) * 0.23 + osc(196.) * 0.16 + osc(261.625) * 0.12)
                    }
                };
                (value.clamp(-0.95, 0.95) * i16::MAX as f32) as i16
            })
            .collect()
    }
    /// Standard mono PCM RIFF/WAVE, 16-bit signed little-endian.
    pub fn wav(self) -> Vec<u8> {
        let samples = self.pcm();
        let len = (samples.len() * 2) as u32;
        let mut out = Vec::with_capacity(44 + len as usize);
        out.extend(b"RIFF");
        out.extend((36 + len).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(SAMPLE_RATE.to_le_bytes());
        out.extend((SAMPLE_RATE * 2).to_le_bytes());
        out.extend(2u16.to_le_bytes());
        out.extend(16u16.to_le_bytes());
        out.extend(b"data");
        out.extend(len.to_le_bytes());
        for s in samples {
            out.extend(s.to_le_bytes());
        }
        out
    }
}
fn hash(mut n: u32) -> u32 {
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb352d);
    n ^= n >> 15;
    n = n.wrapping_mul(0x846ca68b);
    n ^ (n >> 16)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_sounds_are_bounded_deterministic_valid_pcm() {
        for sound in [
            Sound::Ambient,
            Sound::Command,
            Sound::Crisis,
            Sound::Collapse,
            Sound::Conclusion,
        ] {
            let pcm = sound.pcm();
            assert_eq!(pcm.len(), sound.frames());
            assert!(pcm.iter().any(|&v| v.abs() > 500));
            assert!(pcm.iter().all(|&v| v.abs() < i16::MAX));
            let wav = sound.wav();
            assert_eq!(&wav[..4], b"RIFF");
            assert_eq!(&wav[8..12], b"WAVE");
            assert_eq!(wav.len(), 44 + 2 * sound.frames());
            assert_eq!(
                u32::from_le_bytes(wav[40..44].try_into().unwrap()) as usize,
                pcm.len() * 2
            );
            assert_eq!(wav, sound.wav());
        }
    }
    #[test]
    fn ambience_is_near_continuous_at_loop_boundary() {
        let p = Sound::Ambient.pcm();
        assert!((i32::from(p[0]) - i32::from(*p.last().unwrap())).abs() < 1300);
    }
}
