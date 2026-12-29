//! Hears a singer beside the music from the speaker, which the microphone hears too.
//!
//! The room and the speaker make each pitch louder or quieter, and stay the same during a song. So how loud the
//! music alone is in the microphone can be learned from what is played. Whoever sings comes on top of that.

use std::{collections::VecDeque, f32::consts::TAU, time::Duration};

use crate::note_finder::{NoteFinder, SungNote};

/// Three to an octave, from 80 Hz to 3,200 Hz.
const BANDS: usize = 17;
const LOWEST: f32 = 80.0;
/// How often the loudness is looked at.
const LOOK: Duration = Duration::from_millis(20);
/// How slowly the loudness is followed, in seconds.
const SLOWNESS: f32 = 0.15;
/// An echo, and a speaker that is later than it says, bring the music this much later at most.
const LATE: Duration = Duration::from_millis(300);
/// How long the loudness of the music is remembered. It is known before it is heard.
const KEPT: Duration = Duration::from_secs(2);
/// How much louder than the music alone the microphone has to be, in decibels.
const ABOVE: f32 = 6.0;
/// The music alone is taken to be as loud as the microphone is in the quietest part of the time, which is this
/// large. A singer rests, and never sings in all bands at once.
const QUIET_PART: f32 = 0.15;
/// What was learned counts half as much after about a minute, because somebody may turn a knob.
const FADING: f32 = 0.9998;
/// In a band that is quieter than this, in decibels under the loudest, there is no music.
const SILENT: f32 = -90.0;
/// How long after a moment its note is known at the latest.
const THOUGHT: Duration = Duration::from_millis(40);

/// What a singer did at one moment. There are 50 of them in a second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    /// On the clock of the times given to [`Singer::hear`].
    pub at: Duration,
    /// As in MIDI, with the part of a semitone that it is off. `None` when nobody sang.
    pub note: Option<f32>,
}

/// Finds the notes of a singer in the sound of a microphone, with the music at hand that is played meanwhile.
///
/// Like [`NoteFinder`], this is for a thread of its own. It remembers less than a tenth of a second of the sound
/// itself, and otherwise only how loud it was.
pub struct Singer {
    finder: NoteFinder,
    microphone: Loudness,
    music: Loudness,
    /// How loud the music was and will be, oldest first.
    played: VecDeque<Look>,
    shares: Vec<Share>,
    /// How many decibels the microphone is above the music alone in each band, or `None` when nobody knows what
    /// is played.
    above: Option<[f32; BANDS]>,
    /// The notes that were found and whose moment comes later.
    sung: VecDeque<SungNote>,
}

/// How loud each band is at a moment, in decibels.
#[derive(Clone, Copy)]
struct Look {
    at: Duration,
    bands: [f32; BANDS],
}

impl Singer {
    /// Takes the sample rate of the microphone.
    pub fn new(sample_rate: u32) -> Self {
        Self {
            finder: NoteFinder::new(sample_rate),
            microphone: Loudness::new(sample_rate),
            music: Loudness::new(sample_rate),
            played: VecDeque::new(),
            shares: vec![Share::default(); BANDS],
            above: None,
            sung: VecDeque::new(),
        }
    }

    /// Takes what the speaker plays, in one channel and with this sample rate. `heard_at` is when its first sample
    /// is heard. It has to be here before the sound of the microphone from that time.
    pub fn hear_music(&mut self, samples: &[f32], sample_rate: u32, heard_at: Duration) {
        // Another speaker can have another rate.
        if self.music.given_rate != sample_rate {
            self.music = Loudness::new(sample_rate);
        }
        for look in self.music.hear(samples, heard_at) {
            self.played.push_back(look);
            self.played.retain(|old| old.at + KEPT > look.at);
        }
    }

    /// Takes the next samples of the microphone, as [`NoteFinder::hear`] does, and gives the moments in
    /// them, oldest first and a little late.
    pub fn hear(&mut self, samples: &[f32], sung_at: Duration) -> Vec<Moment> {
        let looks = self.microphone.hear(samples, sung_at);
        for look in &looks {
            self.above = self.compare(*look);
        }
        let mut notes = self.finder.hear(samples, sung_at);
        notes.retain(|sung| self.is_sung(sung.note));
        self.sung.extend(notes);
        let moment = |look: Look| {
            let at = look.at.saturating_sub(THOUGHT);
            let mut note = None;
            while let Some(sung) = self.sung.pop_front_if(|sung| sung.sung_at <= at) {
                note = Some(sung.note);
            }
            Moment { at, note }
        };
        looks.into_iter().map(moment).collect()
    }

    fn compare(&mut self, look: Look) -> Option<[f32; BANDS]> {
        let from = look.at.saturating_sub(LATE);
        let is_recent = |music: &&Look| (from..=look.at + LOOK).contains(&music.at);
        let recent: Vec<_> = self.played.iter().filter(is_recent).collect();
        if recent.is_empty() {
            return None;
        }
        Some(std::array::from_fn(|band| {
            let music = recent.iter().map(|music| music.bands[band]);
            self.shares[band].compare(look.bands[band], music)
        }))
    }

    /// Whether the microphone hears more at a note than the music.
    fn is_sung(&self, note: f32) -> bool {
        let frequency = 440.0 * ((note - 69.0) / 12.0).exp2();
        // Most of a voice is in these.
        let overtones = [1.0, 2.0, 3.0].map(|overtone| band_of(frequency * overtone));
        self.above
            .is_some_and(|above| overtones.iter().any(|band| above[*band] >= ABOVE))
    }
}

/// The band that is nearest to a frequency.
fn band_of(frequency: f32) -> usize {
    let band = 3.0 * (frequency / LOWEST).log2();
    (band.round() as usize).min(BANDS - 1)
}

/// How much louder a band is in the microphone than where it is played: how often it was each number of decibels.
#[derive(Clone)]
struct Share {
    counts: [f32; Self::STEPS],
}

impl Default for Share {
    fn default() -> Self {
        Self {
            counts: [0.0; Self::STEPS],
        }
    }
}

impl Share {
    const LOWEST: f32 = -80.0;
    const STEPS: usize = 120;

    /// Takes how loud the band is in the microphone, and how loud it was in the music lately. Gives how many
    /// decibels the microphone is above the music alone.
    fn compare(&mut self, microphone: f32, music: impl Iterator<Item = f32>) -> f32 {
        let (low, high) = music.fold((f32::MAX, f32::MIN), |(low, high), now| {
            (low.min(now), high.max(now))
        });
        if high < SILENT {
            return microphone - SILENT;
        }
        // While a note begins, its sound is still on the way. So only what was there all the time says how much of
        // it arrives, and what was there at any time may still be heard.
        self.learn(microphone - low);
        microphone - high - self.of_music()
    }

    fn learn(&mut self, share: f32) {
        self.counts.iter_mut().for_each(|count| *count *= FADING);
        let step = (share - Self::LOWEST) as usize;
        self.counts[step.min(Self::STEPS - 1)] += 1.0;
    }

    /// The share when nobody sings.
    fn of_music(&self) -> f32 {
        let quiet = self.counts.iter().sum::<f32>() * QUIET_PART;
        let mut sum = 0.0;
        let below = self.counts.iter().take_while(|count| {
            sum += **count;
            sum < quiet
        });
        Self::LOWEST + below.count() as f32
    }
}

/// Follows how loud each band of a sound is.
struct Loudness {
    bands: [Band; BANDS],
    /// The one that the device says it has.
    given_rate: u32,
    sample_rate: u32,
    /// Samples since the last look.
    since: u32,
}

impl Loudness {
    fn new(given_rate: u32) -> Self {
        // Less has no room for the highest band.
        let sample_rate = given_rate.max(8000);
        let band = |number: usize| Band::new(LOWEST * (number as f32 / 3.0).exp2(), sample_rate);
        Self {
            bands: std::array::from_fn(band),
            given_rate,
            sample_rate,
            since: 0,
        }
    }

    fn hear(&mut self, samples: &[f32], first_at: Duration) -> Vec<Look> {
        let rate = f64::from(self.sample_rate);
        let between = (rate * LOOK.as_secs_f64()) as u32;
        let mut looks = Vec::new();
        for (i, sample) in samples.iter().enumerate() {
            // What is not a number would stay for ever.
            let sample = if sample.is_finite() { *sample } else { 0.0 };
            let sample = sample.clamp(-1.0, 1.0);
            self.bands.iter_mut().for_each(|band| band.follow(sample));
            self.since += 1;
            if self.since == between {
                self.since = 0;
                looks.push(Look {
                    at: first_at + Duration::from_secs_f64(i as f64 / rate),
                    bands: self.bands.map(|band| band.decibels()),
                });
            }
        }
        looks
    }
}

/// Lets a third of an octave through, and follows how loud that is.
#[derive(Clone, Copy)]
struct Band {
    gain: f32,
    /// How much of the last value stays, and of the one before.
    stays: [f32; 2],
    last: [f32; 2],
    inputs: [f32; 2],
    share: f32,
    /// The mean square of what came through lately.
    loud: f32,
}

impl Band {
    /// A resonance of second order, with a gain of 1 in its middle.
    fn new(frequency: f32, sample_rate: u32) -> Self {
        /// The middle of the band divided by its width.
        const NARROWNESS: f32 = 4.3;
        let turn = TAU * frequency / sample_rate as f32;
        let width = turn.sin() / (2.0 * NARROWNESS);
        Self {
            gain: width / (1.0 + width),
            stays: [
                2.0 * turn.cos() / (1.0 + width),
                (width - 1.0) / (1.0 + width),
            ],
            last: [0.0; 2],
            inputs: [0.0; 2],
            share: 1.0 - (-1.0 / (SLOWNESS * sample_rate as f32)).exp(),
            loud: 0.0,
        }
    }

    fn follow(&mut self, sample: f32) {
        let [last, before] = self.last;
        let change = sample - self.inputs[1];
        let now = change * self.gain + last * self.stays[0] + before * self.stays[1];
        self.last = [now, last];
        self.inputs = [sample, self.inputs[0]];
        self.loud += (now * now - self.loud) * self.share;
    }

    fn decibels(&self) -> f32 {
        // The smallest number is quieter than every microphone.
        10.0 * (self.loud + 1e-12).log10()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn tone(frequency: f32, rate: u32, seconds: f32) -> Vec<f32> {
        let turn = |i: usize| (i as f32 * frequency / rate as f32).fract() * TAU;
        let length = (seconds * rate as f32) as usize;
        (0..length).map(|i| turn(i).sin()).collect()
    }

    /// How loud the band of 320 Hz is after a second of a tone.
    fn heard(frequency: f32, rate: u32) -> f32 {
        let looks = Loudness::new(rate).hear(&tone(frequency, rate, 1.0), Duration::ZERO);
        looks.last().unwrap().bands[6]
    }

    #[test]
    fn a_band_lets_a_third_of_an_octave_through() {
        for rate in [16_000, 44_100, RATE] {
            // The mean square of a sine is 3 dB under the loudest.
            assert!((heard(320.0, rate) + 3.0).abs() < 0.2, "{rate}");
            for edge in [285.0, 359.0] {
                assert!((heard(edge, rate) + 6.0).abs() < 0.6, "{edge} {rate}");
            }
            assert!(heard(80.0, rate) < -26.0 && heard(1280.0, rate) < -26.0);
        }
        assert!(
            (
                Loudness::new(0).sample_rate,
                Loudness::new(9000).sample_rate
            ) == (8000, 9000)
        );
    }

    #[test]
    fn it_looks_50_times_a_second_whatever_the_buffers_are() {
        for rate in [44_100, RATE] {
            let mut loudness = Loudness::new(rate);
            let start = Duration::from_secs(3);
            let sound = tone(320.0, rate, 1.0);
            let mut looks = Vec::new();
            for (number, buffer) in sound.chunks(441).enumerate() {
                let late = Duration::from_secs_f64((number * 441) as f64 / f64::from(rate));
                looks.extend(loudness.hear(buffer, start + late));
            }
            assert_eq!(looks.len(), 50);
            for (number, look) in (1..).zip(&looks) {
                let off = look.at.abs_diff(start + LOOK * number);
                assert!(off < Duration::from_micros(50), "{off:?}");
            }
            // Nearly two thirds of the power are there after the time that it is followed with.
            assert!((looks[7].bands[6] + 5.0).abs() < 0.3);
        }
    }

    #[test]
    fn a_broken_sound_does_not_stay() {
        let mut loudness = Loudness::new(RATE);
        let broken = [f32::NAN, f32::INFINITY, f32::MIN, f32::MAX];
        loudness.hear(&broken, Duration::ZERO);
        let looks = loudness.hear(&tone(320.0, RATE, 1.0), Duration::ZERO);
        assert!((looks.last().unwrap().bands[6] + 3.0).abs() < 0.2);
    }

    #[test]
    fn silence_is_a_number_too() {
        let looks = Loudness::new(RATE).hear(&[0.0; 960], Duration::ZERO);
        assert_eq!(looks[0].bands, [-120.0; BANDS]);
    }

    #[test]
    fn each_frequency_has_the_nearest_band() {
        let bands = [20.0, 77.0, 80.0, 88.0, 92.0, 320.0, 3225.0, 9000.0].map(band_of);
        assert_eq!(bands, [0, 0, 0, 0, 1, 6, 16, 16]);
    }

    #[test]
    fn the_share_of_the_music_is_learned_while_somebody_sings() {
        // The microphone gets 20 dB less than what is played, and a voice for three quarters of the time.
        let mut share = Share::default();
        for look in 0..1000 {
            let voice = if look % 4 == 0 { 0.0 } else { 15.0 };
            share.compare(-50.0 + voice, [-30.0].into_iter());
        }
        let above = share.compare(-50.0, [-30.0].into_iter());
        assert_eq!(above, 0.0);
        assert_eq!(share.compare(-42.0, [-30.0].into_iter()), 8.0);
        // A note that begins or ends is no singer, and changes nothing.
        for _ in 0..100 {
            assert_eq!(share.compare(-90.0, [-90.0, -30.0].into_iter()), -40.0);
            assert_eq!(share.compare(-50.0, [-30.0, -90.0].into_iter()), 0.0);
        }
    }

    #[test]
    fn a_speaker_that_somebody_turns_up_is_learned_again() {
        let mut share = Share::default();
        // Three minutes at each loudness. Without forgetting, the first one would count for a half.
        for microphone in [-50.0, -40.0] {
            for _ in 0..9000 {
                share.compare(microphone, [-30.0].into_iter());
            }
        }
        assert_eq!(share.of_music(), -10.0);
    }

    #[test]
    fn the_quietest_part_ends_where_it_is_full() {
        let mut share = Share::default();
        // 3 of 20 are exactly the part.
        (share.counts[10], share.counts[20]) = (3.0, 17.0);
        assert_eq!(share.of_music(), Share::LOWEST + 10.0);
    }

    #[test]
    fn without_music_everything_is_a_singer() {
        let mut share = Share::default();
        assert_eq!(share.compare(-60.0, [-90.5, -95.0].into_iter()), 30.0);
        assert_eq!(share.compare(-60.0, [-90.0].into_iter()), 0.0);
    }

    #[test]
    fn a_share_that_no_room_has_does_no_harm() {
        for (microphone, music, learned) in [(0.0, -89.0, 39.0), (-120.0, 0.0, -80.0)] {
            let mut share = Share::default();
            share.compare(microphone, [music].into_iter());
            assert_eq!(share.of_music(), learned);
        }
    }

    /// The notes of a second of a voice that begins at 5 seconds.
    fn notes(singer: &mut Singer) -> Vec<Moment> {
        let moments = singer.hear(&tone(220.0, RATE, 1.0), Duration::from_secs(5));
        assert_eq!(moments.len(), 50);
        let is_sung = |moment: &Moment| moment.note.is_some();
        moments.into_iter().filter(is_sung).collect()
    }

    #[test]
    fn nobody_sings_when_nobody_knows_what_is_played() {
        let mut singer = Singer::new(RATE);
        assert_eq!(notes(&mut singer), []);
        // What was played long before says nothing either.
        singer.hear_music(&[0.0; 4800], RATE, Duration::from_secs(4));
        assert_eq!(notes(&mut singer), []);
        // Another speaker, with another rate.
        let silence = vec![0.0; 16_000];
        singer.hear_music(&silence, 16_000, Duration::from_secs(5));
        assert_eq!(singer.played.len(), 55);
        let notes = notes(&mut singer);
        assert!(notes.len() >= 44, "{}", notes.len());
        assert!(
            notes
                .iter()
                .all(|sung| (sung.note.unwrap() - 57.0).abs() < 0.1)
        );
    }

    #[test]
    fn a_moment_has_the_note_that_was_sung_then() {
        let mut singer = Singer::new(RATE);
        singer.hear_music(&vec![0.0; RATE as usize], RATE, Duration::ZERO);
        let half = RATE as usize / 2;
        let sound = [tone(220.0, RATE, 0.5), tone(440.0, RATE, 0.5)].concat();
        let mut moments = Vec::new();
        for (start, buffer) in (0..).step_by(441).zip(sound.chunks(441)) {
            let at = Duration::from_secs_f64(f64::from(start) / f64::from(RATE));
            moments.extend(singer.hear(buffer, at));
        }
        assert!(moments.is_sorted_by_key(|moment| moment.at));
        let change = Duration::from_secs_f64(half as f64 / f64::from(RATE));
        for Moment { at, note } in moments {
            let is_clear = at.abs_diff(change) > LOOK * 3 / 2 && at > LOOK * 3;
            let expected = if at < change { 57.0 } else { 69.0 };
            let is_right = note.is_some_and(|note| (note - expected).abs() < 0.2);
            assert!(!is_clear || is_right, "{note:?} at {at:?}");
        }
    }

    #[test]
    fn it_forgets_the_music_also_when_nobody_listens() {
        let mut singer = Singer::new(RATE);
        for second in 0..10 {
            singer.hear_music(&vec![0.0; RATE as usize], RATE, Duration::from_secs(second));
        }
        assert_eq!(singer.played.len(), 100);
    }
}
