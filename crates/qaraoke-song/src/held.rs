//! Moves the colour through a syllable that is held.

use std::time::Duration;

use crate::{Channel, Character, LyricLine, Music, Note};

/// A syllable that is held for less changes at once.
const SHORT: Duration = Duration::from_millis(300);
/// Nobody knows how long a syllable before a pause is held, so the colour does not take longer.
const LONGEST: Duration = Duration::from_secs(1);

/// Moves the colour through each syllable that is held, one character after the other. With the
/// channel of the guide melody, the characters follow its notes.
///
/// This changes only when the colour reaches a character, and doing it again with another channel
/// starts from the times of the file. The lines of an NCN song have a time for each character and stay
/// as they are.
pub fn follow_melody(lines: &mut [LyricLine], music: &Music, melody: Option<Channel>) {
    let notes = melody.map_or_else(Vec::new, |channel| music.notes(channel));
    let mut next_line = Duration::MAX;
    for line in lines.iter_mut().rev() {
        if line.is_in_syllables {
            fill(line, next_line, &notes);
        }
        next_line = line.first_start();
    }
}

fn fill(line: &mut LyricLine, next_line: Duration, notes: &[Note]) {
    let LyricLine {
        text, characters, ..
    } = line;
    let mut next = next_line;
    // In a short gap, the next line takes the place of this one halfway.
    let mut room = next_line.saturating_sub(characters[characters.len() - 1].start) / 2;
    for syllable in characters.chunk_by_mut(|a, b| a.start == b.start).rev() {
        let start = syllable[0].start;
        let steps = steps(start, next, room.min(LONGEST), notes);
        let shows = |c: &Character| !text[c.bytes.clone()].trim().is_empty();
        share_out(syllable, shows, &steps);
        next = start;
        room = LONGEST;
    }
}

/// Where the colour is between two characters at the latest: at the start of the syllable, at each
/// further note in it, and at its end, which is at most `room` after the start.
fn steps(start: Duration, next: Duration, room: Duration, notes: &[Note]) -> Vec<Duration> {
    let first = notes.partition_point(|note| note.start + Note::NEAR < start);
    let own = notes[first..].iter();
    let own = own.take_while(|note| note.start + Note::NEAR < next);
    let last = own.clone().last().filter(|note| note.end > note.start);
    let held = last.map_or(next, |note| note.end.min(next));
    let held = held.saturating_sub(start);
    if held < SHORT {
        return vec![start, start];
    }
    let end = start + held.min(room);
    let further = own.map(|note| note.start);
    let further = further.filter(|at| *at > start + Note::NEAR && *at < end);
    let mut steps = vec![start];
    steps.extend(further);
    steps.push(end);
    steps
}

/// Shares the characters out over the notes between the steps, so that each note starts with a whole
/// one. A space goes with the character before it.
fn share_out(syllable: &mut [Character], shows: impl Fn(&Character) -> bool, steps: &[Duration]) {
    let count = syllable.iter().filter(|c| shows(c)).count();
    let notes = steps.len() - 1;
    let mut reached = steps[0];
    let mut at = 0;
    for character in syllable {
        if shows(character) {
            let note = at * notes / count;
            let [first, end] = [note, note + 1].map(|note| (note * count).div_ceil(notes));
            let length = steps[note + 1] - steps[note];
            reached = steps[note] + length * (at - first) as u32 / (end - first) as u32;
            at += 1;
        }
        character.reached = reached;
    }
}

#[cfg(test)]
mod tests;
