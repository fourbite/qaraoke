//! Knows a song by what is in its files, wherever they are.

use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

use sha2::{Digest as _, Sha256};

/// The start of a path that stands for a song which is not here yet. No song file has such a path, because
/// theirs are absolute.
const WAITING: &str = "digest:";

/// The most bytes in a file of a song, far above every limit of the reader. A broken file may have any size.
const LONGEST: u64 = 64 << 20;

/// The SHA-256 of the files of a song, in the order in which the reader gives them, as 64 lower case digits.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Digest(String);

impl Digest {
    /// `None` when the text is none.
    pub fn from_text(text: &str) -> Option<Self> {
        let is_digit = |byte: u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
        (text.len() == 64 && text.bytes().all(is_digit)).then(|| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The path under which everything about the song is kept until a scan finds it.
    pub fn waiting_path(&self) -> PathBuf {
        PathBuf::from(format!("{WAITING}{}", self.0))
    }

    /// The other way round. `None` for the path of a file.
    pub fn waiting_at(path: &Path) -> Option<Self> {
        Self::from_text(path.to_str()?.strip_prefix(WAITING)?)
    }

    pub fn of_files(paths: &[PathBuf]) -> io::Result<Self> {
        let mut files = Sha256::new();
        for path in paths {
            let about = fs::metadata(path)?;
            // Opening a pipe would wait for a writer that may never come.
            if !about.is_file() || about.len() > LONGEST {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            files.update(of(File::open(path)?.take(LONGEST))?);
        }
        Ok(Self::new(files))
    }

    /// Of a song with a single file.
    pub fn of_bytes(bytes: &[u8]) -> Self {
        Self::new(Sha256::new().chain_update(Sha256::digest(bytes)))
    }

    fn new(files: Sha256) -> Self {
        let digits = files.finalize();
        Self(digits.iter().map(|byte| format!("{byte:02x}")).collect())
    }
}

/// Of one file. Each has its own, so that a byte that moves from one file to the next makes a difference.
fn of(mut file: impl Read) -> io::Result<impl AsRef<[u8]>> {
    let mut sum = Sha256::new();
    let mut part = vec![0; 1 << 16];
    loop {
        match file.read(&mut part)? {
            0 => return Ok(sum.finalize()),
            length => sum.update(&part[..length]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_a_digest_only_with_64_digits() {
        let text = "0123456789abcdef".repeat(4);
        let digest = Digest::from_text(&text).unwrap();
        assert_eq!(digest.as_str(), text);
        assert_eq!(
            Digest::waiting_at(&digest.waiting_path()),
            Some(digest.clone())
        );
        assert_eq!(Digest::waiting_at(Path::new(&text)), None);
        for wrong in [&text[1..], &text.to_uppercase(), &text.replace('0', "/")] {
            assert_eq!(Digest::from_text(wrong), None);
        }
    }

    #[test]
    fn a_digest_is_about_what_is_in_the_files_and_in_which() {
        let folder = std::env::temp_dir().join(format!("qaraoke-digest-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let write = |name: &str, bytes: &[u8]| {
            let path = folder.join(name);
            fs::write(&path, bytes).unwrap();
            path
        };
        // More than is read at a time.
        let long = vec![7; 100_000];
        let one = Digest::of_files(&[write("1", &long)]).unwrap();
        assert_eq!(one, Digest::of_files(&[write("2", &long)]).unwrap());
        assert_eq!(one, Digest::of_bytes(&long));
        assert_ne!(one, Digest::of_bytes(&long[1..]));

        let split = [write("3", b"ab"), write("4", b"c")];
        let other = [write("5", b"a"), write("6", b"bc")];
        let split = Digest::of_files(&split).unwrap();
        assert_ne!(split, Digest::of_files(&other).unwrap());
        for none in [folder.join("none"), folder.clone()] {
            assert!(Digest::of_files(&[none]).is_err());
        }
        let huge = folder.join("huge");
        let file = File::create(&huge).unwrap();
        file.set_len(LONGEST).unwrap();
        assert!(Digest::of_files(std::slice::from_ref(&huge)).is_ok());
        file.set_len(LONGEST + 1).unwrap();
        assert!(Digest::of_files(&[huge]).is_err());
        fs::remove_dir_all(folder).unwrap();
    }
}
