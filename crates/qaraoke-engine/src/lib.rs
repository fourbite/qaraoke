//! The player: clock, key, speed, seek, guide melody, short sounds, the strength of the instruments, synthesizer and audio output.
//!
//! [`Output::open`] plays through a device, and [`connect`] renders to memory. Both give
//! [`Controls`] for the interface thread. [`Input::open`] listens to a microphone, and [`listen`] to memory.
//! [`Singer`] finds the notes of a voice in what they hear, and [`Judge`] gives the score.

mod clip;
mod clock;
mod device;
mod dropouts;
mod guide;
mod input;
mod instruments;
mod judge;
mod note_finder;
mod output;
mod player;
mod renderer;
mod singer;
mod sound_font;
mod volume;

pub use clip::{Clip, ClipError};
pub use device::SoundDevice;
pub use dropouts::{DropoutCount, Dropouts};
pub use guide::guess_melody;
pub use input::{Ear, Heard, Input, InputError, input_devices, listen};
pub use instruments::{Instruments, Strengths};
pub use judge::Judge;
pub use note_finder::{NoteFinder, SungNote};
pub use output::{Output, OutputError, output_devices};
pub use player::{Command, Key, Speed, State};
pub use renderer::{Busy, Controls, Renderer, connect};
pub use singer::{Moment, Singer};
pub use sound_font::{SoundFont, SoundFontError};
pub use volume::Volume;

/// The tests of the crate and the ones in `tests` share the songs and sounds they make.
#[cfg(test)]
#[path = "../tests/common/mod.rs"]
#[allow(dead_code)]
mod sounds;
