//! Finds the note that somebody sings, in the sound of a microphone.
//!
//! A voice repeats itself with every round of its wave. The sound is compared with itself a little
//! earlier, and the step back at which the two are most alike is one round. This is the method of
//! McLeod and Wyvill, "A Smarter Way to Find Pitch" (2005), written from the paper.

use std::time::Duration;

/// Half a semitone under 80 Hz and over 1,000 Hz, so that a voice at the edge may waver.
const LOWEST: f32 = 77.7;
const HIGHEST: f32 = 1029.3;
/// Under this a microphone cannot carry the highest note.
const MIN_RATE: u32 = 8000;
/// Enough for a voice, and a fraction of the work of a full rate. In samples a second.
const ENOUGH: u32 = 12_000;
/// How much sound is compared, in seconds: three rounds of the lowest note.
const COMPARED: f32 = 0.04;
/// How many times a second it looks for a note.
const LOOKS: f32 = 50.0;
/// The mean square of a sound that is too quiet to be a voice: 60 dB under the loudest.
const SILENCE: f32 = 1.0 / (1024.0 * 1024.0);
/// Under this, it is noise or several things at once.
const MIN_SURENESS: f32 = 0.7;
/// Two rounds are as much alike as one, so the first step back that comes this close to the best is taken. Nearer
/// to 1, music in the background makes two or three rounds of a voice look like one. Further away, the
/// overtones of a voice look like a note of their own.
const NEAR_BEST: f32 = 0.8;

/// The times of a device are not exact. When they are off by more than this many seconds, sound is missing.
const MAX_SHAKE: f64 = 0.02;

/// What somebody sang at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SungNote {
    /// As in MIDI, where 69 is 440 Hz, with the part of a semitone that it is off.
    pub note: f32,
    /// From 0 to 1: how much the sound is one voice. It is never under 0.7.
    pub sureness: f32,
    /// On the clock of the times given to [`NoteFinder::hear`].
    pub sung_at: Duration,
}

/// Turns the sound of one microphone into notes, 50 times a second.
///
/// This is work for a thread of its own and never for an audio callback: it allocates. It remembers less
/// than a tenth of a second of the sound.
pub struct NoteFinder {
    sample_rate: u32,
    /// Only every n-th sample is kept.
    every: u32,
    skipped: u32,
    /// What is kept in a second.
    rate: f32,
    /// Takes out what would fold back into the voice when samples are left out.
    treble: [Smooth; 3],
    /// Follows the hum and rumble under a voice, to take it out.
    rumble: [Smooth; 2],
    recent: Vec<f32>,
    /// When the last sample so far was sung, in seconds.
    heard_until: f64,
    compared: usize,
    longest_step: usize,
    between_looks: usize,
}

impl NoteFinder {
    pub fn new(sample_rate: u32) -> Self {
        let sample_rate = sample_rate.max(MIN_RATE);
        let every = (sample_rate / ENOUGH).max(1);
        let rate = sample_rate as f32 / every as f32;
        Self {
            sample_rate,
            every,
            skipped: 0,
            rate,
            treble: [Smooth::new(2000.0, sample_rate); 3],
            rumble: [Smooth::new(100.0, sample_rate); 2],
            recent: Vec::new(),
            heard_until: 0.0,
            compared: (rate * COMPARED) as usize,
            // The best step needs a neighbour on each side.
            longest_step: (rate / LOWEST) as usize + 2,
            between_looks: (rate / LOOKS) as usize,
        }
    }

    /// Takes the next samples of one channel and gives the notes in them, oldest first. `sung_at` is when the
    /// first of them reached the microphone: when it came in, less the delay of the microphone.
    ///
    /// With the clock of [`crate::Output::now`], [`crate::Controls::place_at`] tells which place in the
    /// song a note belongs to.
    pub fn hear(&mut self, samples: &[f32], sung_at: Duration) -> Vec<SungNote> {
        let start = sung_at.as_secs_f64();
        if !(..=MAX_SHAKE).contains(&(start - self.heard_until).abs()) {
            self.recent.clear();
        }
        let a_sample = 1.0 / f64::from(self.sample_rate);
        self.heard_until = start + samples.len() as f64 * a_sample;

        let mut notes = Vec::new();
        for (i, sample) in samples.iter().enumerate() {
            self.keep(*sample);
            if self.recent.len() == self.compared + self.longest_step {
                let round = find_round(&self.recent, self.compared);
                let newest = start + i as f64 * a_sample;
                notes.extend(round.and_then(|round| self.note(round, newest)));
                self.recent.drain(..self.between_looks);
            }
        }
        notes
    }

    /// Cleans a sample, and keeps it when it is its turn.
    fn keep(&mut self, sample: f32) {
        // What is not a number would stay in the filters for ever.
        let mut sample = if sample.is_finite() {
            sample.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        for treble in &mut self.treble {
            sample = treble.follow(sample);
        }
        for rumble in &mut self.rumble {
            sample -= rumble.follow(sample);
        }
        self.skipped = (self.skipped + 1) % self.every;
        if self.skipped == 0 {
            self.recent.push(sample);
        }
    }

    /// `newest` is when the last sample was sung, in seconds.
    fn note(&self, round: Peak, newest: f64) -> Option<SungNote> {
        let frequency = self.rate / round.step;
        let is_voice =
            (MIN_SURENESS..).contains(&round.height) && (LOWEST..HIGHEST).contains(&frequency);
        // The middle of all the sound that was compared.
        let age = (self.compared as f32 + round.step) / 2.0 / self.rate;
        is_voice.then(|| SungNote {
            note: 69.0 + 12.0 * (frequency / 440.0).log2(),
            sureness: round.height.min(1.0),
            sung_at: Duration::try_from_secs_f64(newest - f64::from(age)).unwrap_or_default(),
        })
    }
}

/// Follows a sound but not its quick changes.
#[derive(Clone, Copy)]
struct Smooth {
    share: f32,
    value: f32,
}

impl Smooth {
    /// Changes that are quicker than `frequency` get lost.
    fn new(frequency: f32, sample_rate: u32) -> Self {
        let turn = std::f32::consts::TAU * frequency / sample_rate as f32;
        Self {
            share: 1.0 - (-turn).exp(),
            value: 0.0,
        }
    }

    fn follow(&mut self, sample: f32) -> f32 {
        self.value += (sample - self.value) * self.share;
        self.value
    }
}

/// A step back at which the sound is more like itself than just before and after it.
#[derive(Clone, Copy, Debug)]
struct Peak {
    /// In samples, with a fraction.
    step: f32,
    /// 1 when the two are the same.
    height: f32,
}

/// The step back that is one round of the wave. `compared` samples at the end of `sound` are compared with
/// the ones before them.
fn find_round(sound: &[f32], compared: usize) -> Option<Peak> {
    let newest = &sound[sound.len() - compared..];
    let energy: f32 = newest.iter().map(|sample| sample * sample).sum();
    if energy < SILENCE * compared as f32 {
        return None;
    }
    let steps = 0..=sound.len() - compared;
    let alike: Vec<_> = steps.map(|step| likeness(sound, compared, step)).collect();
    // Every sound is like itself a moment ago. Only after it was the opposite can a new round begin.
    let opposite = alike.iter().position(|height| height.is_sign_negative())?;
    let peaks: Vec<_> = (opposite..alike.len() - 1)
        .filter_map(|step| peak(&alike, step))
        .collect();
    let best = peaks.iter().map(|peak| peak.height).fold(0.0, f32::max);
    peaks
        .into_iter()
        .find(|peak| (best * NEAR_BEST..).contains(&peak.height))
}

/// From -1 for the opposite to 1 for the same, and 0 for nothing in common.
fn likeness(sound: &[f32], compared: usize, step: usize) -> f32 {
    let start = sound.len() - compared;
    let (mut product, mut energy) = (0.0, f32::MIN_POSITIVE);
    for (now, before) in sound[start..].iter().zip(&sound[start - step..]) {
        product += now * before;
        energy += now * now + before * before;
    }
    2.0 * product / energy
}

/// Looks between the steps, with a parabola through the three around it.
fn peak(alike: &[f32], step: usize) -> Option<Peak> {
    let (before, here, after) = (alike[step - 1], alike[step], alike[step + 1]);
    if here < before || here <= after {
        return None;
    }
    let slope = (after - before) / 2.0;
    let bend = 2.0 * here - before - after;
    Some(Peak {
        step: step as f32 + slope / bend,
        height: here + slope * slope / bend / 2.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How loud a tone is after a filter, from 0 to 1.
    fn passes(frequency: f32) -> f32 {
        let mut smooth = Smooth::new(1000.0, 48_000);
        let turn = |i: u16| f32::from(i) * frequency / 48_000.0 * std::f32::consts::TAU;
        let samples = (0..9600).map(|i| smooth.follow(turn(i).sin()));
        samples.skip(4800).fold(0.0, f32::max)
    }

    #[test]
    fn a_filter_keeps_what_is_slow() {
        assert!(passes(20.0) > 0.99);
        // Half the power at its own frequency.
        assert!((passes(1000.0) - 0.707).abs() < 0.03);
        assert!(passes(12_000.0) < 0.1);
    }

    #[test]
    fn a_peak_is_found_between_the_steps() {
        let parabola: Vec<_> = (0..5)
            .map(|step| 0.9 - (step as f32 - 2.25).powi(2) * 0.1)
            .collect();
        let found = peak(&parabola, 2).unwrap();
        assert!((found.step - 2.25).abs() < 1e-5, "{found:?}");
        assert!((found.height - 0.9).abs() < 1e-5, "{found:?}");
        assert!(peak(&parabola, 1).is_none());
        assert!(peak(&parabola, 3).is_none());

        // Of two that are as high, the later one, and only one.
        let flat = [0.0, 1.0, 1.0, 0.0];
        assert!(peak(&flat, 1).is_none());
        assert_eq!(peak(&flat, 2).unwrap().step, 1.5);
    }

    #[test]
    fn the_quietest_voice_is_still_heard() {
        // Up for 25 samples and down for 25.
        let wave = |loud: f32| -> Vec<f32> {
            let sign = |i: usize| if i % 50 < 25 { loud } else { -loud };
            (0..600).map(sign).collect()
        };
        let found = find_round(&wave(SILENCE.sqrt()), 400).unwrap();
        assert!((found.step - 50.0).abs() < 0.01, "{found:?}");
        assert!(find_round(&wave(SILENCE.sqrt() * 0.999), 400).is_none());
    }
}
