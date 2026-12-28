//! Splits lyrics into the pieces that people sing, so that each can get its time.

mod syllables;

/// Lyrics in pieces, and what was changed by hand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitLyrics {
    lines: Vec<SplitLine>,
}

/// One line of lyrics in pieces. It always has something to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitLine {
    text: String,
    splits: Vec<usize>,
}

impl SplitLyrics {
    pub fn new(_text: &str) -> Self {
        Self { lines: Vec::new() }
    }

    pub fn from_saved(saved: &str) -> Self {
        Self::new(saved)
    }

    pub fn to_saved(&self) -> String {
        String::new()
    }

    pub fn lines(&self) -> &[SplitLine] {
        &self.lines
    }

    pub fn split(&mut self, _line: usize, _at: usize) -> bool {
        false
    }

    pub fn join(&mut self, _line: usize, _at: usize) -> bool {
        false
    }

    pub fn move_split(&mut self, _line: usize, _from: usize, _to: usize) -> bool {
        false
    }

    pub fn undo(&mut self) -> bool {
        false
    }
}

impl SplitLine {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn splits(&self) -> &[usize] {
        &self.splits
    }

    pub fn pieces(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.text())
    }
}

#[cfg(test)]
mod tests;
