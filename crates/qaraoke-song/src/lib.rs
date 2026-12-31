//! The song model, readers for `.kar` and NCN songs, a writer for `.kar`, text decoding and lyric lines.

mod caught;
mod files;
mod held;
mod kar;
mod lyrics;
mod music;
mod music_file;
mod ncn;
mod new_kar;
#[cfg(test)]
mod random_tests;
mod song;
mod split;
mod tapped;
#[cfg(test)]
mod test_files;
mod text;
mod tracks;

pub use caught::{Catcher, catch, take_catcher};
pub use files::{SongBytes, SongFiles, SongFinder, read_part};
pub use held::follow_melody;
pub use lyrics::{Character, LyricLine};
pub use music::{Beat, Channel, Event, Message, MidiError, Music, Note};
pub use music_file::MusicFile;
pub use new_kar::{Language, NewKar, file_name};
pub use song::{Part, Problem, Song, SongError};
pub use split::{SplitLine, SplitLyrics};
pub use tapped::{KeptWork, Tap, TappedLyrics};
pub use text::{Encoding, count_words, read_text};
