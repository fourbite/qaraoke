//! Splits lyrics into the pieces that people sing, so that each can get its time.

use icu_segmenter::{WordSegmenter, options::WordBreakInvariantOptions};
use unicode_segmentation::UnicodeSegmentation;

mod change;
mod syllables;

/// People type these where they want a split.
const MARKS: [char; 2] = ['-', '/'];
/// At the start of a text in a `.kar` file, these say that it is something else.
pub(crate) const KAR_SIGNS: [char; 3] = ['/', '\\', '@'];
/// Between two pieces in the saved form. The text itself has no control characters.
const SEPARATOR: char = '\u{1F}';

/// Lyrics in pieces: Thai in syllables, and everything else in words. Every split can be changed by hand.
///
/// `docs/formats.md` says how a text is split. When each piece is a text of its own in a
/// `.kar` file, reading that gives the same pieces, as long as each has another time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitLyrics {
    lines: Vec<SplitLine>,
    /// A line before each change, the last one at the end.
    changes: Vec<(usize, SplitLine)>,
}

/// One line of lyrics in pieces. It always has something to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitLine {
    text: String,
    /// Where each piece after the first one starts, in bytes and in order.
    splits: Vec<usize>,
}

impl SplitLyrics {
    /// Splits a text that somebody typed. Lines with nothing to show are left out.
    pub fn new(text: &str) -> Self {
        let find_words = word_finder();
        Self::from_lines(text.split(['\n', '\r']).filter_map(|line| {
            let (text, marks) = take_marks(clean(line).trim());
            let mut splits = marks.clone();
            let ends = marks.iter().copied().chain([text.len()]);
            let mut start = 0;
            for end in ends {
                let pieces = piece_starts(&text[start..end], &find_words);
                splits.extend(pieces.into_iter().map(|at| start + at));
                start = end;
            }
            SplitLine::new(text, splits)
        }))
    }

    /// Reads what [`to_saved`](Self::to_saved) gave. The pieces are exactly those, and nothing is split
    /// again.
    pub fn from_saved(saved: &str) -> Self {
        Self::from_lines(saved.split('\n').filter_map(|line| {
            let mut text = String::new();
            let mut splits = Vec::new();
            for piece in line.split(SEPARATOR) {
                splits.push(text.len());
                text += &clean(piece);
            }
            SplitLine::new(text, splits)
        }))
    }

    /// The pieces as one text, to be kept until the song has its times. The steps that could be undone are
    /// not in it.
    pub fn to_saved(&self) -> String {
        let lines = self.lines.iter().map(|line| {
            let pieces: Vec<_> = line.pieces().collect();
            pieces.join(&SEPARATOR.to_string())
        });
        lines.collect::<Vec<_>>().join("\n")
    }

    pub(crate) fn from_lines(lines: impl Iterator<Item = SplitLine>) -> Self {
        Self {
            lines: lines.collect(),
            changes: Vec::new(),
        }
    }

    pub fn lines(&self) -> &[SplitLine] {
        &self.lines
    }

    /// Splits a line at one of its [`places`](SplitLine::places). Like every change, it gives `false` and
    /// changes nothing when that cannot be done.
    pub fn split(&mut self, line: usize, at: usize) -> bool {
        self.change(line, |line| line.with(line.splits.clone(), at))
    }

    /// Joins the two pieces on both sides of a split.
    pub fn join(&mut self, line: usize, at: usize) -> bool {
        self.change(line, |line| line.without(at))
    }

    /// Moves a split to another place between the splits next to it.
    pub fn move_split(&mut self, line: usize, from: usize, to: usize) -> bool {
        self.change(line, |line| {
            let index = line.splits.binary_search(&from).ok()?;
            let splits = line.with(line.without(from)?, to)?;
            (from != to && splits[index] == to).then_some(splits)
        })
    }

    /// Takes the last change back. Gives `false` when there is none.
    pub fn undo(&mut self) -> bool {
        let Some((line, before)) = self.changes.pop() else {
            return false;
        };
        self.lines[line] = before;
        true
    }

    fn change(
        &mut self,
        line: usize,
        change: impl FnOnce(&SplitLine) -> Option<Vec<usize>>,
    ) -> bool {
        let Some(changed) = self.lines.get_mut(line) else {
            return false;
        };
        let Some(splits) = change(changed) else {
            return false;
        };
        let changed_line = SplitLine {
            text: changed.text.clone(),
            splits,
        };
        self.put(line, changed_line);
        true
    }

    fn put(&mut self, line: usize, new: SplitLine) {
        let before = std::mem::replace(&mut self.lines[line], new);
        self.changes.push((line, before));
    }
}

impl SplitLine {
    /// Leaves out the splits that are not at one of the places. Gives `None` when there is nothing to show.
    pub(crate) fn new(text: String, mut splits: Vec<usize>) -> Option<Self> {
        let shown = text.trim_start();
        let before = text.len() - shown.len();
        let mut line = Self {
            text: shown.trim_end().to_owned(),
            splits: Vec::new(),
        };
        splits.sort_unstable();
        splits.dedup();
        let places: Vec<_> = line.places().collect();
        let splits = splits.into_iter().filter_map(|at| at.checked_sub(before));
        line.splits = splits
            .filter(|at| places.binary_search(at).is_ok())
            .collect();
        (!line.text.is_empty()).then_some(line)
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Where each piece after the first one starts, in bytes of the text and in order.
    pub fn splits(&self) -> &[usize] {
        &self.splits
    }

    /// The pieces in order. Together they are the whole text: a space is at the end of a piece.
    pub fn pieces(&self) -> impl Iterator<Item = &str> {
        let starts = std::iter::once(0).chain(self.splits.iter().copied());
        let ends = self.splits.iter().copied().chain([self.text.len()]);
        starts.zip(ends).map(|(start, end)| &self.text[start..end])
    }

    /// Where the line can be split: before each whole character, but not before a space or a sign that a
    /// `.kar` file uses.
    pub fn places(&self) -> impl Iterator<Item = usize> {
        let characters = self.text.grapheme_indices(true).skip(1);
        let can_start = |character: &str| {
            !character.starts_with(char::is_whitespace) && !character.starts_with(KAR_SIGNS)
        };
        characters.filter_map(move |(at, character)| can_start(character).then_some(at))
    }

    fn with(&self, mut splits: Vec<usize>, at: usize) -> Option<Vec<usize>> {
        let index = splits.binary_search(&at).err()?;
        self.places().find(|place| *place == at)?;
        splits.insert(index, at);
        Some(splits)
    }

    fn without(&self, at: usize) -> Option<Vec<usize>> {
        let index = self.splits.binary_search(&at).ok()?;
        let mut splits = self.splits.clone();
        splits.remove(index);
        Some(splits)
    }
}

fn word_finder() -> impl Fn(&str) -> Vec<usize> {
    let words = WordSegmenter::new_dictionary(WordBreakInvariantOptions::default());
    move |text| words.segment_str(text).collect()
}

/// Leaves out what nobody can see, and writes Thai vowels that can be typed in two ways in one.
pub(crate) fn clean(text: &str) -> String {
    let shown = text.chars().filter_map(|c| match c {
        c if c.is_whitespace() => Some(' '),
        '\u{00AD}' | '\u{200B}' | '\u{2060}' | '\u{FEFF}' => None,
        c => (!c.is_control()).then_some(c),
    });
    let mut text = shown.collect::<String>().replace("เเ", "แ");
    for tone in ["", "\u{0E48}", "\u{0E49}", "\u{0E4A}", "\u{0E4B}"] {
        // ํ and า are ำ, also when the tone mark is between them.
        text = text.replace(&format!("\u{0E4D}{tone}า"), &format!("{tone}ำ"));
    }
    text
}

/// Takes out the marks between two letters, and gives the places where they were. One of several in a row
/// is taken out, and the others are text.
fn take_marks(line: &str) -> (String, Vec<usize>) {
    let mut text = String::new();
    let mut places = Vec::new();
    let mut rest = line;
    while let Some(at) = rest.find(MARKS) {
        let (before, from) = rest.split_at(at);
        let after = from.trim_start_matches(MARKS);
        let marks = &from[..from.len() - after.len()];
        text += before;
        if are_letters(text.chars().next_back(), after.chars().next()) {
            if marks.len() == 1 {
                places.push(text.len());
            }
            text += &marks[1..];
        } else {
            text += marks;
        }
        rest = after;
    }
    (text + rest, places)
}

/// Whether a mark between these two can split. In 24/7 and 1-2-3 it is text.
fn are_letters(before: Option<char>, after: Option<char>) -> bool {
    let (Some(before), Some(after)) = (before, after) else {
        return false;
    };
    let is_letter = |c: char| !c.is_whitespace();
    is_letter(before) && is_letter(after) && !(before.is_numeric() && after.is_numeric())
}

/// Where the pieces of a text start. A sign goes with the word before it, or with the one after it when a
/// space is before the sign.
fn piece_starts(text: &str, find_words: impl Fn(&str) -> Vec<usize>) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut is_after_space = true;
    // Whether the last piece has only signs so far.
    let mut is_open = false;
    for (start, run, words) in runs(text, &find_words(text)) {
        let is_space = run.starts_with(char::is_whitespace);
        if run.starts_with(is_thai_or_alphanumeric) {
            let syllables = syllables_or_word(run, &words).into_iter();
            let own = syllables.filter(|at| *at > 0 || !is_open);
            starts.extend(own.map(|at| start + at));
            is_open = false;
        } else if !is_space && is_after_space && !is_open && !run.starts_with(KAR_SIGNS) {
            starts.push(start);
            is_open = true;
        }
        is_after_space = is_space;
    }
    if is_open {
        starts.pop();
    }
    starts
}

/// The words of a text between these edges, with Thai words that follow each other as one. Each has its start,
/// its text and the edges inside it.
fn runs<'a>(text: &'a str, edges: &[usize]) -> Vec<(usize, &'a str, Vec<usize>)> {
    let words: Vec<_> = edges.windows(2).map(|at| at[0]..at[1]).collect();
    let is_thai = |at: usize| text[at..].starts_with(is_thai);
    let runs = words.chunk_by(|a, b| is_thai(a.start) && is_thai(b.start));
    runs.map(|run| {
        let start = run[0].start;
        let inside = run[1..].iter().map(|word| word.start - start).collect();
        (start, &text[start..run[run.len() - 1].end], inside)
    })
    .collect()
}

fn syllables_or_word(run: &str, words: &[usize]) -> Vec<usize> {
    if run.starts_with(is_thai) {
        syllables::syllables(run, words)
    } else {
        vec![0]
    }
}

/// A letter or mark, but not a digit or ฿.
fn is_thai(c: char) -> bool {
    matches!(c, 'ก'..='\u{0E3A}' | 'เ'..='\u{0E4E}')
}

fn is_thai_or_alphanumeric(c: char) -> bool {
    is_thai(c) || c.is_alphanumeric()
}

#[cfg(test)]
mod tests;
