//! Runs plugins that read other kinds of song files. A plugin is WebAssembly in a closed box: it sees the
//! bytes it is given, and has no file, no network and no clock. Its steps and its memory are limited.
//!
//! docs/plugins.md says what a plugin is, and decision 18 in docs/decisions.md why it is made this way.

mod about;
mod api;
mod limits;
mod plugin;
#[cfg(test)]
mod random_tests;
#[cfg(test)]
mod test_plugins;
#[cfg(test)]
mod tests;

pub use about::About;
pub use api::Part;
pub use plugin::{Failure, Files, Plugin, Reading, Refusal};
