//! The words of a song, as the search needs them.

use std::cmp::Reverse;

use qaraoke_song::count_words;

use crate::index::fold;

/// A line with fewer words says too little to guess its song.
const WORDS_TO_GUESS: usize = 4;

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

    /// The lines that somebody can guess the song by. They say enough, and do not have the title in them,
    /// which is as [`fold`] gives it.
    pub fn lines_to_guess(&self, title: &str) -> impl Iterator<Item = &str> {
        let title = letters(title);
        let lines = self.text.split('\n').zip(self.folded().split('\n'));
        let lines = lines.filter(move |(line, folded)| {
            count_words(line) >= WORDS_TO_GUESS && !letters(folded).contains(&title)
        });
        lines.map(|(line, _)| line.trim())
    }
}

/// Without spaces and marks, because a line can have others than the title.
fn letters(folded: &str) -> String {
    folded.chars().filter(|c| c.is_alphanumeric()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to_guess(title: &str, text: &str) -> Vec<String> {
        let lyrics = Lyrics::new(text.to_owned());
        let title = fold(title);
        let lines = lyrics.lines_to_guess(&title);
        lines.map(str::to_owned).collect()
    }

    #[test]
    fn a_line_to_guess_a_song_by_has_four_words() {
        let text = "One two three\n  One two,  three FOUR \n- one ... two * three -\n1 2 3 4";
        assert_eq!(to_guess("Zoo", text), ["One two,  three FOUR", "1 2 3 4"]);
    }

    #[test]
    fn a_line_in_thai_needs_no_spaces_to_have_four_words() {
        let text = "ฉันรักเธอ\nฉันรักเธอมาก";
        assert_eq!(to_guess("Zoo", text), ["ฉันรักเธอมาก"]);
    }

    #[test]
    fn a_line_with_the_title_in_it_gives_the_song_away() {
        let text = "Twinkle, twinkle, little star\nHow I wonder what you are";
        for title in ["Twinkle twinkle little star", "LITTLE STAR!", "Little-Star"] {
            assert_eq!(to_guess(title, text), ["How I wonder what you are"]);
        }
        assert_eq!(to_guess("Little sun", text).len(), 2);
        let text = "แม่น้ำไหลไปที่ไหนกัน";
        assert!(to_guess("แม่นํ้า", text).is_empty());
        assert_eq!(to_guess("ทะเล", text), [text]);
    }
}
