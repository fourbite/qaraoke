//! The player: clock, key, speed, seek, guide melody, the strength of the instruments, synthesizer and audio output.
//!
//! [`Output::open`] plays through a device, and [`connect`] renders to memory. Both give
//! [`Controls`] for the interface thread.

mod clock;
mod dropouts;
mod guide;
mod instruments;
mod note_finder;
mod output;
mod player;
mod renderer;
mod sound_font;
mod volume;

pub use dropouts::{DropoutCount, Dropouts};
pub use guide::guess_melody;
pub use instruments::{Instruments, Strengths};
pub use note_finder::{NoteFinder, SungNote};
pub use output::{Output, OutputDevice, OutputError, output_devices};
pub use player::{Command, Key, Speed, State};
pub use renderer::{Busy, Controls, Renderer, connect};
pub use sound_font::{SoundFont, SoundFontError};
pub use volume::Volume;

/// The tests of the crate and the ones in `tests` share the songs and sounds they make.
#[cfg(test)]
#[path = "../tests/common/mod.rs"]
#[allow(dead_code)]
mod sounds;
