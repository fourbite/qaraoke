//! Plugins, which other people make.
//!
//! [`Package`] is a look or a script, which the app shows and plays. [`Plugin`] reads another kind of song files. It is
//! WebAssembly in a closed box: it sees the bytes it is given, and has no file, no network and no clock. Its steps and its
//! memory are limited. [`script::Script`] runs a script in a box of the same kind, where its time is limited.
//!
//! docs/plugins.md says what a plugin is, and decision 18 in docs/decisions.md why it is made this way.

mod about;
mod api;
mod colors;
mod limits;
mod package;
mod patience;
mod plugin;
#[cfg(test)]
mod random_tests;
pub mod script;
#[cfg(test)]
mod test_plugins;
#[cfg(test)]
mod tests;
mod typeface;

pub use about::About;
pub use api::Part;
pub use colors::{SELECTED, Token, contrast, gray_of, linear, luminance, veil};
pub use limits::MAX_MEMORY;
pub use package::{
    Color, Drawing, DrawsOn, Kind, Line, Look, LookColors, MOST_IN_ANSWER, MOST_IN_WORDS, Package,
    PackageAbout, Packed, Place, Question, Sounds, Stamp, Unfit, Use, answer_of, hash_of, is_hash,
    is_hidden, named_in_manifest, shown, stamps, words,
};
pub use plugin::{Failure, Files, MAX_STEPS, Plugin, Reading, Refusal};
pub use typeface::{Typeface, Unreadable};
