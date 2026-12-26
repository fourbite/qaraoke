//! Guesses which channel plays what the singer should sing.

use std::time::Duration;

use crate::music::{Channel, Message, Music};

/// How far a note may start from its syllable.
const NEAR: Duration = Duration::from_millis(80);
/// Notes sung one after the other may overlap by this much.
const SLUR: Duration = Duration::from_millis(60);
/// Under this, no channel plays the melody. A melody that is a little loose scores about 0.7.
const MIN_SCORE: f64 = 0.4;

/// The channel whose notes start where syllables start, one at a time.
///
/// `syllables` are the times at which something is sung, in any order. Gives `None` when no channel
/// fits: many songs have no guide melody.
pub fn guess_melody(music: &Music, syllables: &[Duration]) -> Option<Channel> {
    let mut syllables = syllables.to_vec();
    syllables.sort_unstable();
    syllables.dedup();

    let mut best = None;
    let mut best_score = MIN_SCORE;
    for channel in Channel::all().filter(|channel| *channel != Channel::DRUMS) {
        let score = score(&notes(music, channel), &syllables);
        // On a tie the first channel stays.
        if score > best_score {
            (best, best_score) = (Some(channel), score);
        }
    }
    best
}

#[derive(Clone, Copy)]
struct Note {
    start: Duration,
    end: Duration,
}

/// The notes of a channel, by their start.
fn notes(music: &Music, channel: Channel) -> Vec<Note> {
    let mut notes: Vec<Note> = Vec::new();
    let mut open = [None; 128];
    for event in music.events().iter().filter(|e| e.channel == channel) {
        match event.message {
            Message::NoteOn { note, .. } => {
                open[usize::from(note)] = Some(notes.len());
                notes.push(Note {
                    start: event.time,
                    end: event.time,
                });
            }
            Message::NoteOff { note } => {
                if let Some(index) = open[usize::from(note)].take() {
                    notes[index].end = event.time;
                }
            }
            _ => {}
        }
    }
    notes
}

/// From 0 to 1: how well notes and syllables match, times the share of notes that sound alone.
fn score(notes: &[Note], syllables: &[Duration]) -> f64 {
    if notes.is_empty() || syllables.is_empty() {
        return 0.0;
    }
    let starts: Vec<_> = notes.iter().map(|note| note.start).collect();
    let sung = share(syllables, |syllable| is_near(&starts, *syllable));
    let on_words = share(notes, |note| is_near(syllables, note.start));
    if sung + on_words == 0.0 {
        return 0.0;
    }
    let together = notes.windows(2).filter(|pair| overlap(pair[0], pair[1]));
    let alone = 1.0 - together.count() as f64 / notes.len() as f64;
    2.0 * sung * on_words / (sung + on_words) * alone
}

fn share<T>(items: &[T], is_counted: impl Fn(&T) -> bool) -> f64 {
    items.iter().filter(|item| is_counted(item)).count() as f64 / items.len() as f64
}

fn overlap(first: Note, second: Note) -> bool {
    first.start + SLUR > second.start || first.end > second.start + SLUR
}

/// Whether one of `times`, which are in order, is near `time`.
fn is_near(times: &[Duration], time: Duration) -> bool {
    let next = times.partition_point(|other| *other + NEAR < time);
    times.get(next).is_some_and(|other| *other <= time + NEAR)
}

#[cfg(test)]
mod tests;
