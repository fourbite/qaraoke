//! What Qaraoke and a plugin agree on: the names, and the list of parts that goes in both directions.
//! docs/plugins.md describes it.
//!
//! This file needs nothing but the standard library, because the kit for plugins, `qaraoke-plugin`, uses the same one.

/// The number of this API.
pub const API: u64 = 1;

/// The custom section that says what the plugin is, as JSON.
pub const SECTION: &str = "qaraoke";

/// The memory that both sides use.
pub const MEMORY: &str = "memory";
/// `(length: i32) -> i32`: a free place for so many bytes.
pub const SPACE: &str = "qaraoke_space";
/// `(place: i32, length: i32) -> i64`: reads the parts there, and gives the place and the length of the answer.
pub const READ: &str = "qaraoke_read";

pub const KAR: &str = "kar";
pub const MID: &str = "mid";
pub const LYR: &str = "lyr";
pub const CUR: &str = "cur";
/// The part of an answer that says why the plugin cannot read a file.
pub const ERROR: &str = "error";

const MAX_ENDING: usize = 16;

/// How many endings a plugin can open, and how many more files of a song it can ask for. A person reads all of them before
/// the plugin is added.
pub const MOST_ENDINGS: usize = 8;

/// Whether this can be the ending of a file: small letters and digits, without a dot.
pub const fn is_ending(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if !bytes[at].is_ascii_lowercase() && !bytes[at].is_ascii_digit() {
            return false;
        }
        at += 1;
    }
    0 < at && at <= MAX_ENDING
}

/// Whether Qaraoke reads files with this ending itself.
pub const fn is_ours(ending: &str) -> bool {
    matches!(ending.as_bytes(), b"kar" | b"mid" | b"lyr" | b"cur")
}

/// The name of a part and its content.
pub type Part<'a> = (&'a str, &'a [u8]);

/// Gives `None` when a name or a content is too long for its length to be written.
pub fn write_parts(parts: &[Part]) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    for (name, content) in parts {
        bytes.push(u8::try_from(name.len()).ok()?);
        bytes.extend(name.as_bytes());
        bytes.extend(u32::try_from(content.len()).ok()?.to_le_bytes());
        bytes.extend(*content);
    }
    Some(bytes)
}

/// Gives `None` when the bytes are not a list of parts from the first to the last one.
pub fn read_parts(mut bytes: &[u8]) -> Option<Vec<Part<'_>>> {
    let mut parts = Vec::new();
    while let Some((&length, rest)) = bytes.split_first() {
        let (name, rest) = rest.split_at_checked(length.into())?;
        let (length, rest) = rest.split_first_chunk()?;
        let length = usize::try_from(u32::from_le_bytes(*length)).ok()?;
        let (content, rest) = rest.split_at_checked(length)?;
        parts.push((str::from_utf8(name).ok()?, content));
        bytes = rest;
    }
    Some(parts)
}

/// The place and the length of an answer, as [`READ`] gives them.
pub fn split_answer(answer: u64) -> (u32, u32) {
    ((answer >> 32) as u32, answer as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_are_written_as_the_document_says() {
        let bytes = write_parts(&[("lrc", b"[00:01]la"), ("mid", b"")]).unwrap();
        assert_eq!(bytes, b"\x03lrc\x09\0\0\0[00:01]la\x03mid\0\0\0\0");
        assert_eq!(
            read_parts(&bytes).unwrap(),
            [("lrc", &b"[00:01]la"[..]), ("mid", b"")]
        );
        assert_eq!(read_parts(b""), Some(vec![]));
    }

    #[test]
    fn the_lowest_byte_of_a_length_is_the_first() {
        let content = vec![7; 0x01_02_03];
        let bytes = write_parts(&[("mid", &content)]).unwrap();
        assert_eq!(bytes[..8], *b"\x03mid\x03\x02\x01\0");
        assert_eq!(read_parts(&bytes).unwrap(), [("mid", &content[..])]);
    }

    #[test]
    fn a_list_that_ends_too_early_is_none() {
        let bytes = write_parts(&[("kar", b"content")]).unwrap();
        for end in 1..bytes.len() {
            assert_eq!(read_parts(&bytes[..end]), None, "{end} bytes");
        }
        assert_eq!(read_parts(b"\x01\xff\0\0\0\0"), None);
        assert_eq!(read_parts(b"\x01a\xff\xff\xff\xffcontent"), None);
    }

    #[test]
    fn a_name_has_up_to_255_bytes() {
        let longest = "a".repeat(255);
        let bytes = write_parts(&[(&longest, b"1")]).unwrap();
        assert_eq!(read_parts(&bytes).unwrap(), [(&longest[..], &b"1"[..])]);
        assert_eq!(write_parts(&[(&"a".repeat(256), b"1")]), None);
    }

    #[test]
    fn the_upper_half_of_an_answer_is_its_place() {
        assert_eq!(
            split_answer(0x8000_0001_FFFF_FFFE),
            (0x8000_0001, 0xFFFF_FFFE)
        );
    }
}
