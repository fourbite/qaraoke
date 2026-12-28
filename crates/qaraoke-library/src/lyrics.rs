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

#[cfg(test)]
mod tests {
    use super::*;

    fn to_guess(title: &str, text: &str) -> Vec<String> {
        let lyrics = Lyrics::new(text.to_owned());
        let lines = lyrics.lines_to_guess(&fold(title));
        lines.map(str::to_owned).collect()
    }

    #[test]
    fn a_line_to_guess_a_song_by_has_four_words() {
        let text = "One two three\n  One two,  three FOUR \n- one ... two * three -\n1 2 3 4";
        assert_eq!(to_guess("Zoo", text), ["One two,  three FOUR", "1 2 3 4"]);
    }

    #[test]
    fn thai_words_are_counted_with_and_without_spaces() {
        for (line, says_enough) in [
            ("ฉัน รัก เธอ", false),
            ("ฉัน รัก เธอ มาก", true),
            // Three letters are one word, and marks above and below are none.
            ("สวัสดีครับ", false),
            ("รักเธอคนเดียว", false),
            ("รักเธอคนเดียวน", true),
            ("เดินไปด้วยกันที่ริมน้ำ", true),
            ("รักเธอคนเดียว yes", true),
        ] {
            assert_eq!(!to_guess("Zoo", line).is_empty(), says_enough, "{line}");
        }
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
