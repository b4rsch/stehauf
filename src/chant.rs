//! Synthesized monk chant: a short plainchant-style phrase sung by a small
//! male choir with a parallel fifth below (organum), in a stone church.
//!
//! Vowels come from formant synthesis: each harmonic of the voice is weighted
//! by the vocal tract resonances of the vowel being sung.

use std::f64::consts::TAU;

use crate::dsp::{self, Rng, SAMPLE_RATE};

const TONIC: f64 = 110.0; // A2, same key as the horn that follows
const TAIL: f64 = 2.4;
const MAX_HARMONIC_HZ: f64 = 4_500.0;

/// Male formants (frequency, bandwidth, gain) for the vowels used.
#[derive(Clone, Copy)]
enum Vowel {
    A,
    E,
    O,
    U,
}

impl Vowel {
    fn formants(self) -> [(f64, f64, f64); 3] {
        match self {
            Vowel::A => [
                (730.0, 90.0, 1.0),
                (1090.0, 110.0, 0.5),
                (2440.0, 140.0, 0.22),
            ],
            Vowel::E => [
                (530.0, 70.0, 1.0),
                (1840.0, 110.0, 0.4),
                (2480.0, 140.0, 0.25),
            ],
            Vowel::O => [
                (570.0, 80.0, 1.0),
                (840.0, 90.0, 0.55),
                (2410.0, 140.0, 0.15),
            ],
            Vowel::U => [(300.0, 60.0, 1.0), (870.0, 90.0, 0.3), (2240.0, 140.0, 0.1)],
        }
    }
}

/// The phrase: (semitones above the tonic, seconds, vowel).
const PHRASE: [(f64, f64, Vowel); 6] = [
    (0.0, 0.50, Vowel::A),
    (2.0, 0.40, Vowel::E),
    (3.0, 0.65, Vowel::A),
    (5.0, 0.45, Vowel::O),
    (3.0, 0.45, Vowel::A),
    (0.0, 1.40, Vowel::U),
];

fn phrase_len() -> f64 {
    PHRASE.iter().map(|&(_, d, _)| d).sum()
}

/// Semitone offset and formants at time t, with short glides between notes.
fn score(t: f64) -> (f64, [(f64, f64, f64); 3]) {
    const GLIDE: f64 = 0.07;
    let mut start = 0.0;
    for (i, &(note, dur, vowel)) in PHRASE.iter().enumerate() {
        let end = start + dur;
        if t < end || i == PHRASE.len() - 1 {
            let into = t - start;
            if i > 0 && into < GLIDE {
                let (prev_note, _, prev_vowel) = PHRASE[i - 1];
                let x = into / GLIDE;
                let x = x * x * (3.0 - 2.0 * x);
                let a = prev_vowel.formants();
                let b = vowel.formants();
                let mix = std::array::from_fn(|k| {
                    (
                        a[k].0 + (b[k].0 - a[k].0) * x,
                        a[k].1 + (b[k].1 - a[k].1) * x,
                        a[k].2 + (b[k].2 - a[k].2) * x,
                    )
                });
                return (prev_note + (note - prev_note) * x, mix);
            }
            return (note, vowel.formants());
        }
        start = end;
    }
    unreachable!()
}

fn vocal_tract(f: f64, formants: &[(f64, f64, f64); 3]) -> f64 {
    let resonances: f64 = formants
        .iter()
        .map(|&(fc, bw, gain)| gain / (1.0 + ((f - fc) / (bw / 2.0)).powi(2)))
        .sum();
    resonances + 0.02
}

fn envelope(t: f64, len: f64) -> f64 {
    let attack = 0.18;
    let release = 0.6;
    if t < attack {
        let x = t / attack;
        x * x * (3.0 - 2.0 * x)
    } else if t < len - release {
        1.0
    } else if t < len {
        let x = (t - (len - release)) / release;
        (1.0 - x).powi(2)
    } else {
        0.0
    }
}

struct Voice {
    ratio: f64,
    gain: f64,
    detune: f64, // semitones
    vibrato_rate: f64,
    vibrato_phase: f64,
    delay: f64, // seconds the singer comes in late
    phases: Vec<f64>,
}

fn choir(rng: &mut Rng) -> Vec<Voice> {
    let mut voices = Vec::new();
    // five singers on the melody, three a fifth below
    for (count, ratio, gain) in [(5, 1.0, 1.0), (3, 2.0 / 3.0, 0.55)] {
        for _ in 0..count {
            voices.push(Voice {
                ratio,
                gain,
                detune: 0.08 * rng.next(),
                vibrato_rate: 5.2 + 0.6 * rng.next(),
                vibrato_phase: TAU * rng.next(),
                delay: 0.03 * (rng.next() + 1.0),
                phases: vec![0.0; 64],
            });
        }
    }
    voices
}

fn dry() -> Vec<f64> {
    let sr = SAMPLE_RATE as f64;
    let len = phrase_len();
    let mut out = vec![0.0; ((len + TAIL) * sr) as usize];
    let mut rng = Rng(0x00c4_a171_d0e5_0001);
    let mut voices = choir(&mut rng);
    let mut breath = 0.0;

    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f64 / sr;
        if t > len {
            break;
        }
        let mut s = 0.0;
        for v in voices.iter_mut() {
            let tv = (t - v.delay).max(0.0);
            let env = envelope(tv, len - v.delay);
            if env == 0.0 {
                continue;
            }
            let (note, formants) = score(tv);
            let vibrato = 0.15 * (TAU * v.vibrato_rate * t + v.vibrato_phase).sin();
            let f0 = TONIC * v.ratio * 2f64.powf((note + v.detune + vibrato) / 12.0);
            for (n, phase) in v.phases.iter_mut().enumerate() {
                let h = (n + 1) as f64;
                let fh = f0 * h;
                if fh > MAX_HARMONIC_HZ {
                    break;
                }
                *phase = (*phase + TAU * fh / sr) % TAU;
                s += v.gain * env * vocal_tract(fh, &formants) * phase.sin() / h;
            }
        }
        breath += 0.1 * (rng.next() - breath);
        *sample = s + 0.02 * envelope(t, len) * breath;
    }
    out
}

/// Soft-limits peaks where the singers briefly line up in phase, so the
/// phrase keeps an even loudness.
fn tame_peaks(mut x: Vec<f64>) -> Vec<f64> {
    let rms = (x.iter().map(|s| s * s).sum::<f64>() / x.len() as f64).sqrt();
    let knee = 2.5 * rms.max(1e-9);
    for s in &mut x {
        *s = knee * (*s / knee).tanh();
    }
    x
}

pub fn render() -> Vec<i16> {
    dsp::finish(&dsp::reverb(&tame_peaks(dry())))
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
        assert!((5.5..6.5).contains(&secs), "{secs}");
        let peak = s.iter().map(|x| x.unsigned_abs()).max().unwrap();
        assert!(peak > 28_000 && peak <= 29_200, "{peak}");
        assert_eq!(*s.last().unwrap(), 0);
    }

    #[test]
    fn score_follows_phrase() {
        assert_eq!(score(0.2).0, 0.0);
        assert_eq!(score(0.7).0, 2.0);
        assert_eq!(score(phrase_len() - 0.1).0, 0.0);
        // mid-glide between the first two notes
        let (glide, _) = score(0.5 + 0.035);
        assert!(glide > 0.0 && glide < 2.0);
    }
}
