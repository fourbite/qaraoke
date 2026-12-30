//! The words with their times as the lines of a song, and back again to correct them.

use std::{rc::Rc, time::Duration};

use super::{State, Tap, TappedLyrics, whole};
use crate::{
    LyricLine, SplitLyrics,
    split::{KAR_SIGNS, SplitLine, clean},
};

impl TappedLyrics {
    /// The lines of the song, or `None` while a piece has no time.
    ///
    /// A line has no place for the end of a piece that is held. A space after it has that time, because the colour
    /// reaches a space unseen.
    pub fn to_lines(&self) -> Option<Vec<LyricLine>> {
        if !self.has_times() {
            return None;
        }
        let lines = self.words().lines().iter().zip(&self.now.times);
        let lines = lines.map(|(line, taps)| {
            let mut texts = Vec::new();
            for (piece, tap) in line.pieces().zip(taps.iter()) {
                let Tap { start, end } = (*tap)?;
                let (word, space) = piece.split_at(piece.trim_end().len());
                texts.extend([(start, word), (end.unwrap_or(start), space)]);
            }
            LyricLine::new(texts)
        });
        lines.collect()
    }

    /// Takes the words and the times of a song. Every syllable of it is a piece. Their times only have to grow, also by
    /// less than [`APART`](super::APART), so that saving a song and opening it changes none of them.
    pub fn from_lines(lines: &[LyricLine]) -> Self {
        let mut last = None;
        let lines = lines.iter().filter_map(|line| pieces(line, &mut last));
        let (lines, times): (Vec<_>, Vec<_>) = lines.unzip();
        let mut state = State::new(SplitLyrics::from_lines(lines.into_iter()));
        state.times = times;
        state.next = state.first_open();
        Self::with(state)
    }
}

/// The shortest time between two pieces, which are kept in whole milliseconds.
const LEAST: Duration = Duration::from_millis(1);

/// What people see of a syllable. A line starts with something else than a space.
fn shown(syllable: &str, is_first: bool) -> String {
    let syllable = clean(syllable);
    if is_first {
        syllable.trim_start().to_owned()
    } else {
        syllable
    }
}

/// Where a piece can start in a syllable. Spaces and some signs go with the piece before, when there is one.
fn piece_in(syllable: &str, is_first: bool) -> Option<usize> {
    let goes_before = |c: char| c.is_whitespace() || KAR_SIGNS.contains(&c);
    if is_first {
        Some(0)
    } else {
        syllable.find(|c| !goes_before(c))
    }
}

/// A line in pieces with their times. `last` is when the piece before it starts, and then its own last one.
fn pieces(
    line: &LyricLine,
    last: &mut Option<Duration>,
) -> Option<(SplitLine, Rc<Vec<Option<Tap>>>)> {
    let mut text = String::new();
    let mut starts: Vec<(usize, Tap)> = Vec::new();
    // When the space after the last piece comes.
    let mut space = None;
    for syllable in line.characters().chunk_by(|a, b| a.start == b.start) {
        let start = whole(syllable[0].start.saturating_add(LEAST / 2));
        let bytes = syllable[0].bytes.start..syllable[syllable.len() - 1].bytes.end;
        let syllable = shown(&line.text()[bytes], text.is_empty());
        let at = piece_in(&syllable, text.is_empty());
        if syllable.trim().is_empty() {
            space = space.or(Some(start));
        } else if let Some(at) = at.filter(|_| starts.is_empty() || *last < Some(start)) {
            let start = last.map_or(start, |last| start.max(last + LEAST));
            if let Some((_, before)) = starts.last_mut() {
                before.end = space.filter(|end| before.is_held_until(*end, start));
            }
            starts.push((text.len() + at, Tap { start, end: None }));
            *last = Some(start);
            space = None;
        }
        // A line starts with something to see.
        text += if starts.is_empty() { "" } else { &syllable };
    }
    let line = SplitLine::new(text, starts.iter().map(|(at, _)| *at).collect())?;
    let at = std::iter::once(0).chain(line.splits().iter().copied());
    // A line of a file can have hundreds of thousands, so this does not look at each of them.
    let tap = |at| starts.binary_search_by_key(&at, |(start, _)| *start);
    let times = at.map(|at| Some(starts[tap(at).ok()?].1)).collect();
    Some((line, Rc::new(times)))
}
