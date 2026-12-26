//! The song model, readers for `.kar` and NCN songs, text decoding and lyric lines.

mod lyrics;
mod music;

pub use lyrics::{Character, LyricLine};
pub use music::{Channel, Event, Message, MidiError, Music};
