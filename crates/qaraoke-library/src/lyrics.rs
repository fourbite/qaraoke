//! The words of a song, as the search needs them.

use std::cmp::Reverse;

use crate::index::fold;

#[derive(Default)]
pub(crate) struct Lyrics {
    /// As they are shown, line by line.
    text: String,
    /// The same lines as [`fold`] gives them. `None` when that is the same text, as in most Thai songs, so
    /// that thousands of songs do not take twice the memory.
    folded: Option<String>,
}

impl Lyrics {
    pub fn new(text: String) -> Self {
        let lines: Vec<_> = text.split('\n').map(fold).collect();
        let folded = Some(lines.join("\n")).filter(|folded| *folded != text);
        Self { text, folded }
    }

    fn folded(&self) -> &str {
        self.folded.as_deref().unwrap_or(&self.text)
    }

    pub fn has(&self, word: &str) -> bool {
        self.folded().contains(word)
    }

    pub fn has_line_with(&self, words: &[&str]) -> bool {
        let mut lines = self.folded().split('\n');
        lines.any(|line| words.iter().all(|word| line.contains(word)))
    }

    /// The first of the lines that have the most of these words. `None` when one of the words is nowhere.
    pub fn best_line(&self, words: &[&str]) -> Option<&str> {
        if !words.iter().all(|word| self.has(word)) {
            return None;
        }
        let count = |line: &str| words.iter().filter(|word| line.contains(*word)).count();
        let lines = self.text.split('\n').zip(self.folded().split('\n'));
        // Of several, this takes the first one, and `max_by_key` the last.
        let best = lines.min_by_key(|(_, folded)| Reverse(count(folded)));
        best.map(|(line, _)| line)
    }
}
