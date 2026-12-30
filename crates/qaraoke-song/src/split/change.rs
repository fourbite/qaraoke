//! Puts other words in the place of some, and leaves everything else as it is.

use super::{SplitLine, SplitLyrics, clean, piece_starts, word_finder};

impl SplitLyrics {
    /// Takes the lines of the other lyrics in the place of the ones with the same text, from the start and from the
    /// end. So they have the splits that somebody made. Gives how many these are.
    pub(crate) fn keep_lines(&mut self, old: &Self) -> (usize, usize) {
        let is_same = |(new, old): &(&mut SplitLine, &SplitLine)| new.text == old.text;
        let keep = |(new, old): (&mut SplitLine, &SplitLine)| new.splits.clone_from(&old.splits);
        let same = self.lines.iter_mut().zip(&old.lines).take_while(is_same);
        let first = same.map(keep).count();
        let (new, old) = (&mut self.lines[first..], &old.lines[first..]);
        let same = new.iter_mut().rev().zip(old.iter().rev());
        (first, same.take_while(is_same).map(keep).count())
    }

    /// Changes the text of a line. Gives for each of its pieces which one it was before, or `None` when nothing
    /// is different or there would be nothing to show.
    pub(crate) fn change_line(&mut self, line: usize, text: &str) -> Option<Vec<Option<usize>>> {
        let old = self.lines.get(line)?;
        let (new, from) = old.with_text(text)?;
        if new.text == old.text {
            return None;
        }
        self.put(line, new);
        Some(from)
    }
}

impl SplitLine {
    fn with_text(&self, text: &str) -> Option<(Self, Vec<Option<usize>>)> {
        // The space makes the last piece like the others, which are followed by one or by the next piece.
        let text = format!("{} ", clean(text).trim());
        let starts = piece_starts(&text, word_finder());
        // A piece that is only the start of another word is not the same.
        let is_edge = |at: usize| at == text.len() || starts.contains(&at);
        let whole = format!("{} ", self.text);
        let old: Vec<_> = self.pieces().collect();
        let end = whole.len() - 1 - old[old.len() - 1].len();
        let old = [&old[..old.len() - 1], &[&whole[end..]]].concat();

        // How many pieces are the same from the start on, and how many bytes these are.
        let mut rest = &text[..];
        let same = old.iter().map_while(|piece| {
            rest = rest.strip_prefix(*piece)?;
            Some(piece)
        });
        let (first, from) = edges(same, is_edge);
        // The same from the end, in what is left.
        let mut rest = &text[from..];
        let same = old[first..].iter().rev().map_while(|piece| {
            rest = rest.strip_suffix(*piece)?;
            Some(piece)
        });
        let (count, length) = edges(same, |length| is_edge(text.len() - length));
        let (last, to) = (old.len() - count, text.len() - length);

        let mut new = NewLine::default();
        for (number, piece) in old[..first].iter().enumerate() {
            new.push(piece, Some(number));
        }
        new.push_changed(&text[from..to], first..last);
        for (number, piece) in old.iter().enumerate().skip(last) {
            new.push(piece, Some(number));
        }
        new.finish()
    }
}

/// The longest run of pieces from the first one that ends at an edge, and its length in bytes.
fn edges<'a>(
    pieces: impl Iterator<Item = &'a &'a str>,
    is_edge: impl Fn(usize) -> bool,
) -> (usize, usize) {
    let ends = pieces.scan(0, |length, piece| {
        *length += piece.len();
        Some(*length)
    });
    let ends = (1..).zip(ends).filter(|(_, length)| is_edge(*length));
    ends.last().unwrap_or_default()
}

/// A line that is put together, with where its pieces start and which ones they were before.
#[derive(Default)]
struct NewLine {
    text: String,
    pieces: Vec<(usize, Option<usize>)>,
}

impl NewLine {
    fn push(&mut self, piece: &str, was: Option<usize>) {
        self.pieces.push((self.text.len(), was));
        self.text += piece;
    }

    /// Splits a text by itself, in the place of these pieces.
    fn push_changed(&mut self, text: &str, old: std::ops::Range<usize>) {
        let words = SplitLyrics::new(text);
        let Some(line) = words.lines.first() else {
            return;
        };
        let count = line.pieces().count();
        for (number, piece) in line.pieces().enumerate() {
            let was = old.clone().nth(number);
            self.push(piece, was.filter(|_| number == 0 || count == old.len()));
        }
        // It was taken away around the text.
        self.text += &text[text.trim_end().len()..];
    }

    fn finish(self) -> Option<(SplitLine, Vec<Option<usize>>)> {
        let starts = self.pieces.iter().map(|(at, _)| *at).collect();
        let line = SplitLine::new(self.text, starts)?;
        let was = |at: usize| {
            let mut pieces = self.pieces.iter();
            pieces.find(|piece| piece.0 == at).and_then(|piece| piece.1)
        };
        let all = std::iter::once(0).chain(line.splits.iter().copied());
        let from = all.map(was).collect();
        Some((line, from))
    }
}
