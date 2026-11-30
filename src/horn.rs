//! Synthesized horn call: one long, low brass blast with a big hall reverb.
//!
//! Brass character comes from brightness that follows loudness: quiet parts
//! are dark, the swell opens up the upper harmonics.

use std::f64::consts::TAU;

pub const SAMPLE_RATE: u32 = 44_100;

const FUNDAMENTAL: f64 = 110.0; // A2
const BLAST: f64 = 3.6; // seconds of sounding note
const TAIL: f64 = 2.8; // seconds of echo and reverb after the note

/// Loudness envelope 0..1: breathy onset, swell, long sustain, fade.
fn envelope(t: f64) -> f64 {
    let attack = 0.35;
    let release = 0.7;
    if t < attack {
        let x = t / attack;
        x * x * (3.0 - 2.0 * x) * 0.75
    } else if t < BLAST - release {
        // slow crescendo through the sustain
        let x = (t - attack) / (BLAST - release - attack);
        0.75 + 0.25 * (x * std::f64::consts::PI / 2.0).sin()
    } else if t < BLAST {
        let x = (t - (BLAST - release)) / release;
        (1.0 - x).powi(2)
    } else {
        0.0
    }
}

/// Pitch factor: starts a semitone flat and lips up, then a slow vibrato.
fn pitch(t: f64) -> f64 {
    let scoop = -(-t / 0.12).exp(); // semitones
    let vibrato_depth = 0.12 * ((t - 0.8) / 0.8).clamp(0.0, 1.0); // semitones
    let vibrato = vibrato_depth * (TAU * 4.8 * t).sin();
    2f64.powf((scoop + vibrato) / 12.0)
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        // xorshift64*, deterministic so the sound is identical on every run
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let v = self.0.wrapping_mul(0x2545_f491_4f6c_dd1d);
        (v >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }
}

fn dry() -> Vec<f64> {
    let sr = SAMPLE_RATE as f64;
    let total = ((BLAST + TAIL) * sr) as usize;
    let mut out = vec![0.0; total];

    // A slightly detuned second voice for width (kept quiet so the beating
    // stays a gentle swell), plus a sub octave for weight.
    let voices = [(1.0, 1.0), (1.0015, 0.3), (0.5, 0.25)];
    let mut phases = vec![[0.0f64; 24]; voices.len()];
    let mut rng = Rng(0x5eed_4a11_90d0_0001);
    let mut breath = 0.0;

    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f64 / sr;
        let env = envelope(t);
        if env == 0.0 && t > BLAST {
            break;
        }
        let brightness = 0.3 + 0.55 * env;
        let f0 = FUNDAMENTAL * pitch(t);
        let mut s = 0.0;
        for (v, &(ratio, gain)) in voices.iter().enumerate() {
            let f = f0 * ratio;
            let mut amp = 1.0;
            for (n, phase) in phases[v].iter_mut().enumerate() {
                let fh = f * (n + 1) as f64;
                if fh > 7_000.0 {
                    break;
                }
                *phase = (*phase + TAU * fh / sr) % TAU;
                s += gain * amp * phase.sin() / ((n + 1) as f64).powf(0.6);
                amp *= brightness;
            }
        }
        // Breath noise, low-passed, mostly in the onset.
        breath += 0.08 * (rng.next() - breath);
        let breath_env = 0.15 * (-t / 0.25).exp() + 0.02;
        *sample = env * s + breath_env * env.sqrt() * breath * 4.0;
    }
    out
}

/// Two dull reflections, like the call coming back from a valley wall.
fn echo(input: &[f64]) -> Vec<f64> {
    let sr = SAMPLE_RATE as f64;
    let taps = [((0.42 * sr) as usize, 0.32), ((0.95 * sr) as usize, 0.14)];
    let mut out = input.to_vec();
    for (delay, gain) in taps {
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
fn reverb(input: &[f64]) -> Vec<f64> {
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

pub fn render() -> Vec<i16> {
    let mixed = reverb(&echo(&dry()));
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
pub fn wav() -> Vec<u8> {
    let samples = render();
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
    fn length_and_level() {
        let s = render();
        let secs = s.len() as f64 / SAMPLE_RATE as f64;
        assert!((6.0..7.0).contains(&secs), "{secs}");
        let peak = s.iter().map(|x| x.unsigned_abs()).max().unwrap();
        assert!(peak > 28_000 && peak <= 29_200, "{peak}");
        assert_eq!(*s.last().unwrap(), 0);
    }

    #[test]
    fn wav_header() {
        let w = wav();
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(&w[8..16], b"WAVEfmt ");
        assert_eq!(
            u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize,
            w.len() - 8
        );
    }
}
