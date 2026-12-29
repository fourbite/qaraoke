//! How well a song was sung: the notes of a singer beside the ones of the guide melody.

use std::time::Duration;

use qaraoke_song::{Channel, Music, Note};

use crate::player::Key;

/// How far from its place in the song a note may be sung and still be right.
const SHAKE: Duration = Duration::from_millis(150);
/// Up to this many semitones off, a note is right.
const RIGHT: f32 = 0.5;
/// From here on it is wrong.
const WRONG: f32 = 1.0;
/// The share of a note that has to be sung. The rest is for breath and for the letters without a tone.
const ENOUGH: f32 = 0.5;
/// What a wrong moment takes away, for each right one. Somebody who only speaks is right now and then too.
const FINE: f32 = 0.25;
/// Less than this says nothing about a singer.
const LEAST: u8 = 25;

/// Compares what is sung with the guide melody of one song.
pub struct Judge {
    notes: Vec<Judged>,
    /// The longest note of the melody, so that nobody has to look further back.
    longest: Duration,
}

struct Judged {
    note: Note,
    /// How many moments of it somebody listened to.
    heard: f32,
    /// How many of them were right, less the fine for the wrong ones.
    right: f32,
}

impl Judge {
    /// Takes the channel of the guide melody.
    pub fn new(music: &Music, melody: Channel) -> Self {
        let notes = music.notes(melody).into_iter();
        let notes: Vec<_> = notes.filter(|note| note.end > note.start).collect();
        let longest = notes.iter().map(|note| note.end - note.start).max();
        let judged = |note| Judged {
            note,
            heard: 0.0,
            right: 0.0,
        };
        Self {
            longest: longest.unwrap_or_default(),
            notes: notes.into_iter().map(judged).collect(),
        }
    }

    /// Takes one moment: what somebody sang, or `None` for nothing, while this place of the song was heard in
    /// this key. All moments have to be equally long. The note is a MIDI number with a fraction.
    pub fn hear(&mut self, place: Duration, sung: Option<f32>, key: Key) {
        let due = self.sounding(place, Duration::ZERO).next();
        if let Some(due) = due {
            self.notes[due].heard += 1.0;
        }
        let Some(sung) = sung else {
            return;
        };
        let how_right = |at: usize| {
            let pitch = f32::from(self.notes[at].note.pitch) + f32::from(key.semitones());
            (at, rightness(sung - pitch))
        };
        // Of several that are as right, the one that is due.
        let due = self.sounding(place, Duration::ZERO);
        let near = due.chain(self.sounding(place, SHAKE)).map(how_right);
        let best = near.reduce(|best, next| if next.1 > best.1 { next } else { best });
        if let Some((at, right)) = best {
            self.notes[at].right += right - (1.0 - right) * FINE;
        }
    }

    /// The notes that sound at this place, or so shortly before or after it.
    fn sounding(&self, place: Duration, shake: Duration) -> impl Iterator<Item = usize> + use<'_> {
        let from = place.saturating_sub(shake);
        let first = from.saturating_sub(self.longest);
        let first = self.notes.partition_point(|it| it.note.start < first);
        let notes = self.notes.iter().enumerate().skip(first);
        notes
            .take_while(move |(_, it)| it.note.start <= place + shake)
            .filter(move |(_, it)| from < it.note.end)
            .map(|(at, _)| at)
    }

    /// From 1 to 100, over the notes that were listened to. `None` when that was less than half of the melody,
    /// when there is none, and when nobody sang.
    pub fn score(&self) -> Option<u8> {
        let length = |it: &Judged| (it.note.end - it.note.start).as_secs_f32();
        let all: f32 = self.notes.iter().map(length).sum();
        let heard = || self.notes.iter().filter(|it| it.heard > 0.0);
        let listened: f32 = heard().map(length).sum();
        if listened * 2.0 < all {
            return None;
        }
        let value = |it: &Judged| (it.right / (it.heard * ENOUGH)).clamp(-1.0, 1.0) * length(it);
        let score = heard().map(value).sum::<f32>() / listened * 100.0;
        // Without a melody this is no number, and then it is 0.
        let score = score.round() as u8;
        (score >= LEAST).then_some(score)
    }
}

/// From 0 to 1 for a note that is this many semitones off, in any octave.
fn rightness(off: f32) -> f32 {
    let off = (off + 6.0).rem_euclid(12.0) - 6.0;
    ((WRONG - off.abs()) / (WRONG - RIGHT)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sounds::midi;

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn melody() -> Channel {
        Channel::from_number(1).unwrap()
    }

    /// A judge for notes with a pitch, a start and an end in milliseconds.
    fn judge(notes: &[(u8, u32, u32)]) -> Judge {
        // A song has at least one note, and this one is on another channel.
        let mut events = vec![(0, vec![0x91, 40, 100]), (10, vec![0x81, 40, 0])];
        for (pitch, start, end) in notes {
            events.push((*start, vec![0x90, *pitch, 100]));
            events.push((*end, vec![0x80, *pitch, 0]));
        }
        let events: Vec<_> = events.iter().map(|(at, event)| (*at, &event[..])).collect();
        Judge::new(&Music::from_midi(&midi(&events)).unwrap(), melody())
    }

    /// Lets the judge hear this note from one place to another, 50 times a second.
    fn sing(judge: &mut Judge, from: u64, to: u64, sung: Option<f32>) {
        for place in (from..to).step_by(20) {
            judge.hear(ms(place), sung, Key::default());
        }
    }

    /// Four notes, each half a second long and half a second after the one before.
    const FOUR: [(u8, u32, u32); 4] = [
        (60, 1000, 1500),
        (62, 2000, 2500),
        (64, 3000, 3500),
        (65, 4000, 4500),
    ];

    /// The score when each of the four notes is sung this many semitones off, or not at all.
    fn four(off: [Option<f32>; 4]) -> Option<u8> {
        let mut judge = judge(&FOUR);
        for ((pitch, start, end), off) in FOUR.iter().zip(off) {
            let sung = off.map(|off| f32::from(*pitch) + off);
            sing(&mut judge, u64::from(*start), u64::from(*end), sung);
        }
        judge.score()
    }

    #[test]
    fn a_note_is_right_in_every_octave_and_up_to_half_a_semitone_off() {
        for right in [0.0, 0.5, -0.5, 12.0, -12.4, 24.3, -36.0] {
            assert_eq!(four([Some(right); 4]), Some(100), "{right}");
            assert_eq!(rightness(right), 1.0, "{right}");
        }
        for wrong in [1.0, -1.0, 6.0, -6.0, 11.0, 13.0] {
            assert_eq!(four([Some(wrong); 4]), None, "{wrong}");
            assert_eq!(rightness(wrong), 0.0, "{wrong}");
        }
        assert_eq!(rightness(0.75), 0.5);
    }

    #[test]
    fn a_wrong_note_costs_more_than_one_that_nobody_sings() {
        let (right, wrong) = (Some(0.0), Some(3.0));
        assert_eq!(four([right, None, right, None]), Some(50));
        assert_eq!(four([right, right, right, None]), Some(75));
        // A quarter of a right one, of which half of the time is enough.
        assert_eq!(four([right, wrong, right, right]), Some(63));
        assert_eq!(four([None; 4]), None);
        assert_eq!(four([right, None, None, None]), Some(25));
        assert_eq!(four([right, None, None, Some(1.0)]), None);
    }

    #[test]
    fn half_of_a_note_is_enough() {
        let mut judge = judge(&[(60, 1000, 2000)]);
        sing(&mut judge, 1000, 1500, None);
        sing(&mut judge, 1500, 2000, Some(60.0));
        assert_eq!(judge.score(), Some(100));
        sing(&mut judge, 1000, 2000, None);
        assert_eq!(judge.score(), Some(50));
    }

    #[test]
    fn early_and_late_is_as_right_up_to_a_limit() {
        // All of it beside the note, which somebody listens to as well.
        let beside = |from, to| {
            let mut judge = judge(&[(60, 1000, 1100)]);
            sing(&mut judge, 1000, 1100, None);
            sing(&mut judge, from, to, Some(60.0));
            judge.score()
        };
        assert_eq!(beside(860, 960), Some(100));
        assert_eq!(beside(1100, 1200), Some(100));
        assert_eq!(beside(1240, 1260), Some(40));
        assert_eq!(beside(1250, 1400), None);
        assert_eq!(beside(700, 850), None);
        assert_eq!(beside(850, 870), Some(40));
    }

    #[test]
    fn a_note_beside_another_one_is_the_one_that_was_meant() {
        let mut judge = judge(&[(60, 1000, 1200), (67, 1200, 1400)]);
        // Each is a tenth of a second late.
        sing(&mut judge, 1000, 1100, None);
        sing(&mut judge, 1100, 1300, Some(60.0));
        sing(&mut judge, 1300, 1400, Some(67.0));
        assert_eq!(judge.score(), Some(100));
    }

    #[test]
    fn of_two_notes_that_are_as_right_the_one_that_is_due_counts() {
        let mut judge = judge(&[(60, 1000, 1200), (72, 1200, 1400)]);
        sing(&mut judge, 1000, 1200, Some(60.0));
        sing(&mut judge, 1200, 1400, None);
        assert_eq!(judge.score(), Some(50));
    }

    #[test]
    fn a_long_note_counts_more_and_a_short_one_after_it_is_found() {
        let notes = [(60, 0, 3000), (72, 100, 200), (62, 4000, 5000)];
        let mut first = judge(&notes);
        sing(&mut first, 0, 3000, Some(60.0));
        sing(&mut first, 4000, 5000, None);
        // 3 seconds of 4, and the short one is the same note in another octave.
        assert_eq!(first.score(), Some(75));
    }

    #[test]
    fn only_what_was_listened_to_counts_and_that_is_half_at_least() {
        let mut judge = judge(&FOUR);
        sing(&mut judge, 1000, 1500, Some(60.0));
        assert_eq!(judge.score(), None, "a quarter");
        sing(&mut judge, 4000, 4500, Some(65.0));
        assert_eq!(judge.score(), Some(100), "a half");
    }

    #[test]
    fn without_a_melody_there_is_no_score() {
        // A note that the file does not end is none.
        for notes in [&[][..], &[(60, 1000, 1000)]] {
            let mut judge = judge(notes);
            sing(&mut judge, 0, 3000, Some(60.0));
            assert_eq!(judge.score(), None);
        }
    }

    #[test]
    fn the_key_moves_the_melody() {
        let mut judge = judge(&[(60, 0, 1000)]);
        for place in (0..1000).step_by(20) {
            judge.hear(ms(place), Some(63.0), Key::new(3));
        }
        assert_eq!(judge.score(), Some(100));
    }
}
