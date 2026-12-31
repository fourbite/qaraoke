//! Turns the bytes of a song into text, and counts its words.

use icu_segmenter::{WordSegmenter, options::WordBreakInvariantOptions};

/// How the text of a song is stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Encoding {
    Utf8,
    /// The usual one for Thai karaoke files.
    Windows874,
}

impl Encoding {
    /// Guesses from as much text of the song as there is: a few Windows-874 letters alone can look
    /// like UTF-8.
    pub(crate) fn detect(bytes: &[u8]) -> Self {
        match std::str::from_utf8(bytes) {
            Ok(_) => Self::Utf8,
            // The end of the text is missing, in the middle of a letter. The rest is UTF-8.
            Err(error)
                if error.error_len().is_none() && !bytes[..error.valid_up_to()].is_ascii() =>
            {
                Self::Utf8
            }
            Err(_) => Self::Windows874,
        }
    }

    pub(crate) fn decode(self, bytes: &[u8]) -> String {
        self.decode_pieces([bytes]).concat()
    }

    /// Decodes pieces that follow each other. A letter that is cut in two comes with its second part.
    pub(crate) fn decode_pieces<'a>(
        self,
        pieces: impl IntoIterator<Item = &'a [u8]>,
    ) -> Vec<String> {
        let encoding = match self {
            Self::Utf8 => encoding_rs::UTF_8,
            Self::Windows874 => encoding_rs::WINDOWS_874,
        };
        let mut decoder = encoding.new_decoder_without_bom_handling();
        pieces
            .into_iter()
            .map(|piece| {
                let room = decoder.max_utf8_buffer_length(piece.len());
                let mut text = String::with_capacity(room.unwrap_or_default());
                // The room is enough for the whole piece, so one call reads all of it.
                let _ = decoder.decode_to_string(piece, &mut text, false);
                text
            })
            .collect()
    }
}

/// Turns the bytes of a text file into text, and guesses how it is stored. The mark that some editors put at the start is
/// left out.
pub fn read_text(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    Encoding::detect(bytes).decode(bytes)
}

/// A title or a name: one line of a sensible length. Gives `None` when there is nothing to show.
pub(crate) fn name(text: &str) -> Option<String> {
    const LONGEST: usize = 200;
    let text: String = text.chars().filter(|c| !c.is_control()).collect();
    let name: String = text.trim().chars().take(LONGEST).collect();
    (!name.is_empty()).then_some(name)
}

/// How many words a text has, also in Thai, which has no spaces between them.
pub fn count_words(text: &str) -> usize {
    let words = WordSegmenter::new_dictionary(WordBreakInvariantOptions::default());
    let pieces = words.segment_str(text).iter_with_word_type();
    // Spaces and signs are pieces too.
    pieces.filter(|(_, kind)| kind.is_word_like()).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_words_and_not_what_is_between_them() {
        for (text, words) in [
            ("", 0),
            (" - ... * ", 0),
            ("One two,  three FOUR!", 4),
            ("don't 1 2", 3),
            ("ฉันรักเธอ", 3),
            ("ฉัน รัก เธอ", 3),
            ("ฉันรักเธอมาก", 4),
            ("สวัสดีครับ", 2),
            ("รักเธอ yes", 3),
        ] {
            assert_eq!(count_words(text), words, "{text}");
        }
    }

    /// สวัสดี in Windows-874.
    const HELLO: &[u8] = b"\xCA\xC7\xD1\xCA\xB4\xD5";

    #[test]
    fn detects_both_encodings() {
        assert_eq!(Encoding::detect(b"hello"), Encoding::Utf8);
        assert_eq!(Encoding::detect("สวัสดี".as_bytes()), Encoding::Utf8);
        assert_eq!(Encoding::detect(HELLO), Encoding::Windows874);
    }

    #[test]
    fn a_letter_cut_off_at_the_end_does_not_change_the_guess() {
        let text = "สวัสดี".as_bytes();
        assert_eq!(Encoding::detect(&text[..text.len() - 1]), Encoding::Utf8);
        // One Thai letter after English: not a cut UTF-8 letter.
        assert_eq!(Encoding::detect(b"La la \xE0"), Encoding::Windows874);
    }

    #[test]
    fn decodes_both_encodings() {
        assert_eq!(Encoding::Windows874.decode(HELLO), "สวัสดี");
        assert_eq!(Encoding::Utf8.decode("สวัสดี".as_bytes()), "สวัสดี");
        // A byte that has no letter still takes its place.
        assert_eq!(Encoding::Windows874.decode(b"\xA1\xFF\xA2"), "ก\u{FFFD}ข");
        // What looks like a mark for another encoding does not override the choice.
        assert_eq!(
            Encoding::Windows874.decode(b"\xEF\xBB\xBF").chars().count(),
            3
        );
    }

    #[test]
    fn a_text_file_is_read_without_its_mark() {
        assert_eq!(read_text(b"\xEF\xBB\xBFla"), "la");
        assert_eq!(read_text("สวัสดี".as_bytes()), "สวัสดี");
        assert_eq!(read_text(HELLO), "สวัสดี");
    }

    #[test]
    fn a_letter_cut_in_two_comes_with_its_second_part() {
        let pieces: [&[u8]; 3] = [b"a\xE0", b"\xB8", b"\x81b"];
        assert_eq!(Encoding::Utf8.decode_pieces(pieces), ["a", "", "กb"]);
    }

    #[test]
    fn a_name_is_one_short_line() {
        assert_eq!(name(" รัก\r\n").as_deref(), Some("รัก"));
        assert_eq!(name(" \r\n"), None);
        assert_eq!(name(&"ก".repeat(300)), Some("ก".repeat(200)));
        assert_eq!(name(&"ก".repeat(200)), Some("ก".repeat(200)));
    }
}
