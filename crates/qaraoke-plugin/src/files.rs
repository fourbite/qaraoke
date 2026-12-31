//! What a plugin gets and what it gives back.

use std::fmt::Display;

use crate::api::{CUR, ERROR, KAR, LYR, MID, Part, read_parts, write_parts};

/// The files of one song, by their endings.
pub struct Files<'a>(Vec<Part<'a>>);

impl<'a> Files<'a> {
    /// For the tests of a plugin: each file with its ending, in small letters and without a dot.
    pub fn new(files: &[(&'a str, &'a [u8])]) -> Self {
        Self(files.to_vec())
    }

    /// The content of the file with this ending, when it is there.
    pub fn get(&self, ending: &str) -> Option<&'a [u8]> {
        let mut files = self.0.iter();
        files.find_map(|(name, content)| (*name == ending).then_some(*content))
    }

    /// The same, with a reason when it is not there.
    pub fn need(&self, ending: &str) -> Result<&'a [u8], Reason> {
        self.get(ending)
            .ok_or_else(|| Reason(format!("the .{ending} file is missing")))
    }
}

/// A song in files that Qaraoke reads itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Song {
    /// Such as [`NewKar::bytes`](crate::NewKar::bytes) makes.
    Kar(Vec<u8>),
    /// The three parts of an NCN song.
    Ncn {
        mid: Vec<u8>,
        lyr: Vec<u8>,
        cur: Vec<u8>,
    },
}

/// Why a plugin cannot read a file, for the person who wants to sing it. The app shows up to 200 characters.
///
/// Every text and every error becomes one with `?` or `into`.
#[derive(Debug, PartialEq, Eq)]
pub struct Reason(pub String);

// This works because a reason itself cannot be displayed.
impl<T: Display> From<T> for Reason {
    fn from(text: T) -> Self {
        Self(text.to_string())
    }
}

/// Reads the list of parts from the app, and writes the one that goes back.
pub(crate) fn answer(input: &[u8], read: fn(&Files) -> Result<Song, Reason>) -> Vec<u8> {
    let files = read_parts(input).ok_or_else(|| "the list of files is damaged".into());
    let song = files.and_then(|files| read(&Files(files)));
    let parts = match &song {
        Ok(Song::Kar(kar)) => vec![(KAR, &kar[..])],
        Ok(Song::Ncn { mid, lyr, cur }) => vec![(MID, &mid[..]), (LYR, lyr), (CUR, cur)],
        Err(Reason(text)) => vec![(ERROR, text.as_bytes())],
    };
    write_parts(&parts).expect("nothing in the memory of a plugin is too long")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_found_by_their_ending() {
        let files = Files::new(&[("lrc", b"words"), ("mid", b"music")]);
        assert_eq!(files.get("mid"), Some(&b"music"[..]));
        assert_eq!(files.get("cur"), None);
        assert_eq!(files.need("lrc"), Ok(&b"words"[..]));
        let reason = Reason("the .cur file is missing".into());
        assert_eq!(files.need("cur"), Err(reason));
    }

    #[test]
    fn each_answer_has_its_parts() {
        let input = write_parts(&[("lrc", b"la")]).unwrap();
        let kar = answer(&input, |files| Ok(Song::Kar(files.need("lrc")?.to_vec())));
        assert_eq!(read_parts(&kar).unwrap(), [("kar", &b"la"[..])]);
        let ncn = answer(&input, |_| {
            let [mid, lyr, cur] = [b"1", b"2", b"3"].map(|bytes| bytes.to_vec());
            Ok(Song::Ncn { mid, lyr, cur })
        });
        let expected: [Part; 3] = [("mid", b"1"), ("lyr", b"2"), ("cur", b"3")];
        assert_eq!(read_parts(&ncn).unwrap(), expected);
        let reason = answer(&input, |_| Err("ไม่มีเวลา".into()));
        assert_eq!(
            read_parts(&reason).unwrap(),
            [("error", "ไม่มีเวลา".as_bytes())]
        );
    }

    #[test]
    fn a_damaged_list_is_a_reason_too() {
        let song = answer(b"\x03lr", |_| Ok(Song::Kar(Vec::new())));
        let reason = &b"the list of files is damaged"[..];
        assert_eq!(read_parts(&song).unwrap(), [("error", reason)]);
    }
}
