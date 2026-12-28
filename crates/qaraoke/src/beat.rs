//! The test of the lyric timing: a beat to hear every second, and a flash that goes with the lyrics.

use std::{sync::Arc, time::Duration};

use qaraoke_song::Music;

const SECOND: Duration = Duration::from_secs(1);

/// How long one flash is.
const FLASH: Duration = Duration::from_millis(120);

/// The least time between the starts of two flashes. More than three in a second are dangerous to some
/// people, and somebody who holds a key down moves the flash many times in a second.
const FLASH_PAUSE: Duration = Duration::from_millis(500);

/// Beats of a drum, one every second for an hour, the first after a second.
pub fn beats() -> Arc<Music> {
    // With 500 ticks in a quarter note and the usual tempo, one tick is a millisecond.
    const HEAD: &[u8] = b"MThd\0\0\0\x06\0\0\0\x01\x01\xF4MTrk";
    // After 900 ms the snare drum on channel 10, and its end 100 ms later.
    const BEAT: &[u8] = &[0x87, 0x04, 0x99, 38, 127, 100, 0x89, 38, 0];
    const END: &[u8] = &[0, 0xFF, 0x2F, 0];
    // The first beat waits as long as the others.
    let mut track = vec![100, 0x89, 38, 0];
    track.extend(BEAT.repeat(3600));
    track.extend(END);
    let length = (track.len() as u32).to_be_bytes();
    let file = [HEAD, &length, &track].concat();
    Arc::new(Music::from_midi(&file).expect("the beats are a song"))
}

/// Where the beats are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeatPlace {
    /// What is heard now, as far as the speaker says.
    pub heard: Duration,
    /// The same with the setting of the user, as the lyrics have it.
    pub shown: Duration,
}

#[derive(Default)]
pub struct Flash {
    /// Where the beats were when the last one started.
    last: Option<Duration>,
}

impl Flash {
    /// Whether the light is on at this place.
    pub fn is_on(&mut self, BeatPlace { heard, shown }: BeatPlace) -> bool {
        // The beats started again.
        self.last = self.last.filter(|last| *last <= heard);
        let since_beat = Duration::from_nanos(u64::from(shown.subsec_nanos()));
        let may_start = heard >= self.last.unwrap_or_default() + FLASH_PAUSE;
        if shown >= SECOND && since_beat < FLASH && may_start {
            self.last = Some(heard);
        }
        self.last.is_some_and(|last| heard < last + FLASH)
    }
}

#[cfg(test)]
mod tests {
    use qaraoke_song::{Channel, Message};

    use super::*;

    const fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    #[test]
    fn a_drum_sounds_every_second() {
        let beats = beats();
        let starts: Vec<_> = beats
            .events()
            .iter()
            .filter(|event| matches!(event.message, Message::NoteOn { .. }))
            .collect();
        assert_eq!(starts.len(), 3600);
        for (second, start) in (1..).zip(starts) {
            assert_eq!(start.time, Duration::from_secs(second));
            assert_eq!(start.channel, Channel::DRUMS);
        }
    }

    /// The starts of the flashes in this many milliseconds, with the delay of the lyrics at each.
    fn flashes(length: u64, delay: impl Fn(u64) -> u64) -> Vec<u64> {
        let mut flash = Flash::default();
        let mut was_on = false;
        let mut starts = Vec::new();
        for at in (0..length).step_by(10) {
            let shown = ms(at).saturating_sub(ms(delay(at)));
            let is_on = flash.is_on(BeatPlace {
                heard: ms(at),
                shown,
            });
            if is_on && !was_on {
                starts.push(at);
            }
            was_on = is_on;
        }
        starts
    }

    #[test]
    fn the_light_goes_on_with_each_beat_and_later_by_the_setting() {
        assert_eq!(flashes(3500, |_| 0), [1000, 2000, 3000]);
        assert_eq!(flashes(3500, |_| 250), [1250, 2250, 3250]);
    }

    #[test]
    fn a_flash_is_short() {
        let mut flash = Flash::default();
        let at = |at| BeatPlace {
            heard: ms(at),
            shown: ms(at),
        };
        assert!(flash.is_on(at(1000)));
        assert!(flash.is_on(at(1119)));
        assert!(!flash.is_on(at(1120)));
        // Whoever looks later than that has missed it.
        assert!(!Flash::default().is_on(at(1120)));
    }

    #[test]
    fn a_setting_that_moves_all_the_time_gives_two_flashes_a_second_at_most() {
        // It jumps from one end to the other with every look.
        let starts = flashes(20_000, |at| at / 10 * 50 % 1000);
        assert!(starts.len() > 10);
        for pair in starts.windows(2) {
            assert!(pair[1] - pair[0] >= 500, "{pair:?}");
        }
    }

    #[test]
    fn starting_again_and_again_does_not_flash() {
        let mut flash = Flash::default();
        for _ in 0..10 {
            for at in (0..400).step_by(10) {
                let place = BeatPlace {
                    heard: ms(at),
                    shown: ms(at + 1000),
                };
                assert!(!flash.is_on(place));
            }
        }
    }
}

pub fn trial_0(a: u8) -> u8 {
    if a > 3 { a - 1 } else { a }
}

pub fn trial_1(a: u8) -> u8 {
    if a > 4 { a - 1 } else { a }
}

pub fn trial_2(a: u8) -> u8 {
    if a > 5 { a - 1 } else { a }
}

pub fn trial_3(a: u8) -> u8 {
    if a > 6 { a - 1 } else { a }
}

pub fn trial_4(a: u8) -> u8 {
    if a > 7 { a - 1 } else { a }
}

#[cfg(windows)]
pub fn other(a: u8) -> u8 {
    a + 1
}

#[cfg(test)]
mod trial_tests {
    #[test]
    fn trial_works() {
        assert_eq!([3, 4, 20].map(super::trial_0), [3, 3, 19]);
        assert_eq!([4, 5, 20].map(super::trial_1), [4, 4, 19]);
        assert_eq!([5, 6, 20].map(super::trial_2), [5, 5, 19]);
        assert_eq!([6, 7, 20].map(super::trial_3), [6, 6, 19]);
        assert_eq!([7, 8, 20].map(super::trial_4), [7, 7, 19]);
    }
}
