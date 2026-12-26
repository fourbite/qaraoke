//! The player: clock, key, speed, seek, guide melody, synthesizer and audio output.
//!
//! [`Output::open_default`] plays through a device, and [`connect`] renders to memory. Both give
//! [`Controls`] for the interface thread.

mod clock;
mod guide;
mod music;
mod output;
mod player;
mod renderer;
mod sound_font;

pub use guide::guess_melody;
pub use music::{Channel, Event, Message, MidiError, Music};
pub use output::{Output, OutputError};
pub use player::{Command, Key, Speed, State};
pub use renderer::{Busy, Controls, Renderer, connect};
pub use sound_font::{SoundFont, SoundFontError};

/// The tests of the crate and the ones in `tests` share the songs and sounds they make.
#[cfg(test)]
#[path = "../tests/common/mod.rs"]
#[allow(dead_code)]
mod sounds;
