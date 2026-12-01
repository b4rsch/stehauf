//! Synthesized horn call: one long, low brass blast with a big hall reverb.
//!
//! Brass character comes from brightness that follows loudness: quiet parts
//! are dark, the swell opens up the upper harmonics.

use std::f64::consts::TAU;

use crate::dsp::{self, Rng, SAMPLE_RATE};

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

pub fn render() -> Vec<i16> {
    let echoed = dsp::echo(&dry(), &[(0.42, 0.32), (0.95, 0.14)]);
    dsp::finish(&dsp::reverb(&echoed))
}

pub fn wav() -> Vec<u8> {
    dsp::wav(&render())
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
}
