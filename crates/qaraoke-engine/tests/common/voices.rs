//! Voices that are made here. No person was recorded.

use std::f32::consts::TAU;

use super::RATE;

/// The loudness of a voice near the microphone: the square root of the mean square.
pub const LOUD: f32 = 0.1;
/// Where the mouth makes a vowel louder, in Hz, and how much.
const AH: [(f32, f32); 3] = [(750.0, 1.0), (1200.0, 0.6), (2600.0, 0.2)];
const EE: [(f32, f32); 3] = [(300.0, 1.0), (2300.0, 0.3), (3000.0, 0.2)];
const OO: [(f32, f32); 3] = [(350.0, 1.0), (800.0, 0.2), (2400.0, 0.03)];
pub const VOWELS: [[(f32, f32); 3]; 3] = [AH, EE, OO];

/// The same numbers each time, evenly from -1 to 1.
pub struct Noise(pub u32);

impl Noise {
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

pub fn frequency(note: f32) -> f32 {
    440.0 * ((note - 69.0) / 12.0).exp2()
}

pub fn loudness(samples: &[f32]) -> f32 {
    (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32).sqrt()
}

/// Makes the sound this loud.
pub fn at(loud: f32, mut samples: Vec<f32>) -> Vec<f32> {
    let gain = loud / loudness(&samples);
    samples.iter_mut().for_each(|sample| *sample *= gain);
    samples
}

pub fn mix(one: &[f32], other: &[f32]) -> Vec<f32> {
    one.iter().zip(other).map(|(a, b)| a + b).collect()
}

/// How loud a vowel makes each overtone up to 5,000 Hz.
fn strengths(frequency: f32, vowel: [(f32, f32); 3]) -> Vec<f32> {
    let overtones = (1..=(5000.0 / frequency) as usize).map(|number| {
        let at = frequency * number as f32;
        let near = |(formant, loud): (f32, f32)| loud / (1.0 + ((at - formant) / 120.0).powi(2));
        (vowel.into_iter().map(near).sum::<f32>() + 0.05) / number as f32
    });
    overtones.collect()
}

/// A voice that sings the note `melody` gives for each second. Its rounds are never quite alike, and there is
/// breath in it.
pub fn sing(seconds: f32, vowel: [(f32, f32); 3], melody: impl Fn(f32) -> f32) -> Vec<f32> {
    let mut noise = Noise(1);
    let (mut turn, mut waver) = (0.0_f32, 0.0_f32);
    let mut overtones = Vec::new();
    let samples = (0..(seconds * RATE as f32) as usize).map(|i| {
        waver += (noise.next() - waver) * 0.01;
        let frequency = frequency(melody(i as f32 / RATE as f32) + waver);
        if i % 48 == 0 {
            overtones = strengths(frequency, vowel);
        }
        turn = (turn + frequency / RATE as f32).fract();
        // Each overtone follows from the two before it, which is quicker than asking for its sine.
        let (sine, cosine) = (turn * TAU).sin_cos();
        let (mut before, mut now) = (0.0, sine);
        let mut sample = noise.next() * 0.03;
        for strength in &overtones {
            sample += now * strength;
            (before, now) = (now, 2.0 * cosine * now - before);
        }
        sample
    });
    at(LOUD, samples.collect())
}
