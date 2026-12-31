//! A file for somebody who puts words on its music, or corrects the ones it has.

use std::path::Path;

use crate::{
    Encoding, LyricLine, Music, Problem, SongError,
    files::{error, read_file, stem},
    kar,
    music::MAX_BYTES,
};

/// The music of a `.mid` or `.kar` file, with what else the file says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MusicFile {
    pub music: Music,
    /// The bytes of the file, for [`NewKar`](crate::NewKar).
    pub midi: Vec<u8>,
    /// The name of the file when it has no title.
    pub title: String,
    pub artist: Option<String>,
    /// Empty when there are none, or none that can be read.
    pub lyrics: Vec<LyricLine>,
}

impl MusicFile {
    /// Without an encoding, it is detected.
    pub fn open(path: &Path, encoding: Option<Encoding>) -> Result<Self, SongError> {
        let bytes = read_file(path, MAX_BYTES)?;
        kar::read_any(&bytes, encoding, &stem(path))
            .map_err(|midi| error(path, Problem::Midi(midi)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_files::{Folder, QUARTER, TEXT, TRACK_NAME, song, windows_874};

    fn open(name: &str, bytes: &[u8], encoding: Option<Encoding>) -> Result<MusicFile, SongError> {
        MusicFile::open(&Folder::new().add(name, bytes), encoding)
    }

    #[test]
    fn a_song_has_its_words_title_and_artist() {
        let words = windows_874("สวัสดี");
        let title = windows_874("@Tเพลง");
        let texts = [
            (0, TRACK_NAME, &b"Words"[..]),
            (0, TEXT, &title),
            (0, TEXT, b"@TSomebody"),
            (500, TEXT, &words),
        ];
        let bytes = song(QUARTER, &[&texts]);
        let file = open("a.kar", &bytes, None).unwrap();
        assert_eq!(file.title, "เพลง");
        assert_eq!(file.artist.as_deref(), Some("Somebody"));
        assert_eq!(file.lyrics[0].text(), "สวัสดี");
        assert_eq!(file.midi, bytes);
        let file = open("a.kar", &bytes, Some(Encoding::Utf8)).unwrap();
        assert_ne!(file.lyrics[0].text(), "สวัสดี");
    }

    #[test]
    fn music_without_words_still_says_what_it_is() {
        let title = windows_874("@Tเพลง");
        let bytes = song(
            QUARTER,
            &[&[(0, TEXT, &title[..]), (0, TEXT, b"@TSomebody")]],
        );
        let file = open("a.mid", &bytes, None).unwrap();
        assert_eq!(file.title, "เพลง");
        assert_eq!(file.artist.as_deref(), Some("Somebody"));
        assert_eq!(file.lyrics, []);
        assert_eq!(file.music, Music::from_midi(&bytes).unwrap());
        assert_eq!(file.midi, bytes);

        let file = open("Wind.mid", &song(QUARTER, &[]), None).unwrap();
        assert_eq!((&file.title[..], file.artist), ("Wind", None));
        let refused = open("a.mid", b"no music", None).unwrap_err();
        assert!(matches!(refused.problem, Problem::Midi(_)));
    }
}
