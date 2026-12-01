//! Shared audio building blocks: noise, echo, hall reverb, WAV encoding.

pub const SAMPLE_RATE: u32 = 44_100;

pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> f64 {
        // xorshift64*, deterministic so the sound is identical on every run
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let v = self.0.wrapping_mul(0x2545_f491_4f6c_dd1d);
        (v >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }
}

/// Dull reflections `(delay seconds, gain)`, like a call coming back from a valley wall.
pub fn echo(input: &[f64], taps: &[(f64, f64)]) -> Vec<f64> {
    let sr = SAMPLE_RATE as f64;
    let mut out = input.to_vec();
    for &(delay, gain) in taps {
        let delay = (delay * sr) as usize;
        let mut lowpass = 0.0;
        for i in delay..input.len() {
            lowpass += 0.25 * (input[i - delay] - lowpass);
            out[i] += gain * lowpass;
        }
    }
    out
}

/// Schroeder reverb: parallel combs into series allpasses. Long delays and
/// high feedback for a big stone hall.
pub fn reverb(input: &[f64]) -> Vec<f64> {
    let combs = [
        (2803, 0.90),
        (2911, 0.89),
        (2684, 0.91),
        (2560, 0.90),
        (2299, 0.88),
        (2441, 0.89),
    ];
    let allpasses = [(556, 0.5), (441, 0.5), (225, 0.5)];

    let mut wet = vec![0.0; input.len()];
    for &(delay, feedback) in &combs {
        let mut buf = vec![0.0; delay];
        let mut lowpass = 0.0;
        for (i, &x) in input.iter().enumerate() {
            let y = buf[i % delay];
            lowpass += 0.4 * (y - lowpass); // damping: highs die faster
            buf[i % delay] = x + lowpass * feedback;
            wet[i] += y / combs.len() as f64;
        }
    }
    for &(delay, g) in &allpasses {
        let mut buf = vec![0.0; delay];
        for (i, s) in wet.iter_mut().enumerate() {
            let b = buf[i % delay];
            let y = -g * *s + b;
            buf[i % delay] = *s + g * y;
            *s = y;
        }
    }
    input
        .iter()
        .zip(&wet)
        .map(|(d, w)| 0.75 * d + 0.9 * w)
        .collect()
}

/// Normalizes to just below full scale and fades the last 50 ms to silence.
pub fn finish(mixed: &[f64]) -> Vec<i16> {
    let peak = mixed.iter().fold(0.0f64, |m, s| m.max(s.abs())).max(1e-9);
    let fade = (0.05 * SAMPLE_RATE as f64) as usize;
    let len = mixed.len();
    mixed
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let edge = ((len - i) as f64 / fade as f64).min(1.0);
            (s / peak * 0.89 * edge * i16::MAX as f64) as i16
        })
        .collect()
}

/// 16-bit mono PCM WAV.
pub fn wav(samples: &[i16]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_header() {
        let w = wav(&[0, 1, -1]);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(&w[8..16], b"WAVEfmt ");
        assert_eq!(w.len(), 44 + 6);
        assert_eq!(
            u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize,
            w.len() - 8
        );
    }
}
