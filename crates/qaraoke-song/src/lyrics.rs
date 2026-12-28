//! Lyric lines, split into the characters a singer sees.

use std::{ops::Range, time::Duration};

use unicode_segmentation::UnicodeSegmentation;

/// More characters than this can need more rows than fit on the stage.
const LONGEST_LINE: usize = 120;

/// One line of lyrics. It always has at least one character that shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LyricLine {
    pub(crate) text: String,
    pub(crate) characters: Vec<Character>,
    /// Whether the file has a time for each syllable only, and not for each character.
    pub(crate) is_in_syllables: bool,
}

/// A whole character: a consonant together with its vowel and tone marks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Character {
    /// Its bytes in the text of the line.
    pub bytes: Range<usize>,
    /// When it is sung as the file has it, from the start of the song. Never before the character to its
    /// left.
    pub start: Duration,
    /// When the colour reaches it. This is later than `start` inside a syllable that is held, see
    /// [`follow_melody`](crate::follow_melody).
    pub reached: Duration,
}

impl LyricLine {
    /// Joins pieces of text, each with the time it is sung.
    ///
    /// A piece can be a syllable or a single code point. Files time a vowel or tone mark apart from
    /// its consonant, so a character takes the latest time of its parts.
    ///
    /// Gives `None` when there is nothing to show.
    pub fn new<'a>(pieces: impl IntoIterator<Item = (Duration, &'a str)>) -> Option<Self> {
        let mut text = String::new();
        // Where each piece ends in the text, with the latest time so far.
        let mut piece_ends: Vec<(usize, Duration)> = Vec::new();
        let mut start = Duration::ZERO;
        for (time, piece) in pieces {
            for c in piece.chars() {
                // A control character has no width to fill, and shaping refuses a line break.
                // Space at the start would push the line off centre.
                if !c.is_control() && !(text.is_empty() && c.is_whitespace()) {
                    text.push(c);
                }
            }
            start = start.max(time);
            piece_ends.push((text.len(), start));
        }
        text.truncate(text.trim_end().len());
        if text.is_empty() {
            return None;
        }

        let mut pieces = piece_ends.into_iter().peekable();
        let characters = text
            .grapheme_indices(true)
            .map(|(at, character)| {
                let end = at + character.len();
                while pieces.next_if(|(piece_end, _)| *piece_end < end).is_some() {}
                let (_, start) = *pieces
                    .peek()
                    .expect("the last piece ends at or after the text");
                Character {
                    bytes: at..end,
                    start,
                    reached: start,
                }
            })
            .collect();
        Some(Self {
            text,
            characters,
            is_in_syllables: false,
        })
    }

    /// Like [`LyricLine::new`], and splits a line that is too long for the stage: at a space, or
    /// between two characters when it has none. Gives no line when there is nothing to show.
    pub(crate) fn fitting<'a>(pieces: impl IntoIterator<Item = (Duration, &'a str)>) -> Vec<Self> {
        let Some(whole) = Self::new(pieces) else {
            return Vec::new();
        };
        let mut lines = Vec::new();
        let mut rest = whole.characters();
        while rest.len() > LONGEST_LINE {
            let is_space = |c: &Character| whole.text[c.bytes.clone()].trim().is_empty();
            let space = rest[..=LONGEST_LINE].iter().rposition(is_space);
            let (line, after) = rest.split_at(space.map_or(LONGEST_LINE, |at| at + 1));
            lines.extend(whole.part(line));
            rest = after;
        }
        lines.extend(whole.part(rest));
        lines
    }

    fn part(&self, characters: &[Character]) -> Option<Self> {
        Self::new(
            characters
                .iter()
                .map(|c| (c.start, &self.text[c.bytes.clone()])),
        )
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn characters(&self) -> &[Character] {
        &self.characters
    }

    /// When the first character is sung.
    pub fn first_start(&self) -> Duration {
        self.characters[0].start
    }

    /// When the last character is sung.
    pub fn last_start(&self) -> Duration {
        self.characters[self.characters.len() - 1].start
    }

    /// How many bytes of the text have the colour at `position`. Always at the edge of a character.
    pub fn sung_bytes(&self, position: Duration) -> usize {
        let sung = self.characters.partition_point(|c| c.reached <= position);
        self.characters[..sung].last().map_or(0, |c| c.bytes.end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    /// Each character with its start in milliseconds.
    fn characters(line: &LyricLine) -> Vec<(&str, u128)> {
        line.characters()
            .iter()
            .map(|c| (&line.text()[c.bytes.clone()], c.start.as_millis()))
            .collect()
    }

    #[test]
    fn marks_stay_with_their_consonant() {
        for (word, expected) in [
            ("ที่", vec!["ที่"]),
            ("น้ำ", vec!["น้ำ"]),
            ("ผู้", vec!["ผู้"]),
            ("ปิ่น", vec!["ปิ่", "น"]),
            ("เก็บ", vec!["เ", "ก็", "บ"]),
            ("ก๋วยเตี๋ยว", vec!["ก๋", "ว", "ย", "เ", "ตี๋", "ย", "ว"]),
        ] {
            let line = LyricLine::new([(ms(5), word)]).unwrap();
            let split: Vec<_> = characters(&line).into_iter().map(|(c, _)| c).collect();
            assert_eq!(split, expected);
        }
    }

    #[test]
    fn a_character_starts_with_the_last_of_its_parts() {
        let line = LyricLine::new([
            (ms(100), "ป"),
            (ms(110), "\u{0E34}"),
            (ms(120), "\u{0E48}"),
            (ms(200), "น"),
        ])
        .unwrap();
        assert_eq!(characters(&line), [("ปิ่", 120), ("น", 200)]);
    }

    #[test]
    fn a_syllable_starts_at_once() {
        let line = LyricLine::new([(ms(100), "สวัส"), (ms(300), "ดี")]).unwrap();
        assert_eq!(
            characters(&line),
            [("ส", 100), ("วั", 100), ("ส", 100), ("ดี", 300)]
        );
    }

    #[test]
    fn time_never_goes_back_along_a_line() {
        let line = LyricLine::new([(ms(300), "ก"), (ms(100), "ข"), (ms(400), "ค")]).unwrap();
        assert_eq!(characters(&line), [("ก", 300), ("ข", 300), ("ค", 400)]);
        assert_eq!((line.first_start(), line.last_start()), (ms(300), ms(400)));
    }

    #[test]
    fn sung_bytes_stop_at_whole_characters() {
        let line = LyricLine::new([(ms(100), "ที่"), (ms(200), "นี่")]).unwrap();
        let sung = |at| &line.text()[..line.sung_bytes(ms(at))];
        assert_eq!(line.first_start(), ms(100));
        assert_eq!(sung(99), "");
        assert_eq!(sung(100), "ที่");
        assert_eq!(sung(199), "ที่");
        assert_eq!(sung(200), "ที่นี่");
    }

    #[test]
    fn a_line_with_nothing_to_show_is_no_line() {
        assert_eq!(LyricLine::new([]), None);
        assert_eq!(LyricLine::new([(ms(1), ""), (ms(2), " \r\n")]), None);
    }

    #[test]
    fn space_around_a_line_is_dropped() {
        let line = LyricLine::new([(ms(1), " \tก "), (ms(2), " ข"), (ms(3), "  ")]).unwrap();
        assert_eq!(line.text(), "ก  ข");
        assert_eq!((line.first_start(), line.last_start()), (ms(1), ms(2)));
    }

    #[test]
    fn odd_text_still_makes_a_line() {
        let line = LyricLine::new([(ms(1), "\u{0E48}"), (ms(2), "\nก\t"), (ms(3), "")]).unwrap();
        assert_eq!(characters(&line), [("\u{0E48}", 1), ("ก", 2)]);
    }

    #[test]
    fn a_long_line_is_split_at_a_space() {
        let split = |text: &str| -> Vec<String> {
            LyricLine::fitting([(ms(1), text)])
                .iter()
                .map(|line| line.text().to_owned())
                .collect()
        };
        let (a, b) = ("ที่".repeat(LONGEST_LINE), "น้ำ".repeat(LONGEST_LINE));
        assert_eq!(split(&a), [a.as_str()]);
        assert_eq!(split(&format!("{a} {b}")), [a.as_str(), &b]);
        assert_eq!(split(&format!("{a}{b}ก")), [a.as_str(), &b, "ก"]);
        assert_eq!(split(&format!("ก ข {a}")), ["ก ข", &a]);
        assert_eq!(split(&format!("ก{}ข", " ".repeat(200))), ["ก", "ข"]);
        assert_eq!(split("  "), [""; 0]);
    }

    #[test]
    fn a_split_line_keeps_its_times() {
        let text = format!("{} ข", "ก".repeat(LONGEST_LINE));
        let times = (0..).map(ms);
        let lines = LyricLine::fitting(times.zip(text.split_inclusive(|_: char| true)));
        assert_eq!(lines[0].last_start(), ms(119));
        assert_eq!(characters(&lines[1]), [("ข", 121)]);
    }
}
