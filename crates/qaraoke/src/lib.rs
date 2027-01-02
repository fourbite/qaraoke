//! The parts of the app, apart from `main.rs` so that examples can show one of them alone.

pub mod background;
pub mod backups;
mod beat;
pub mod between_songs;
pub mod countdown;
mod demo;
pub mod displays;
mod ending;
pub mod host;
pub mod idle;
pub mod language;
pub mod log;
#[cfg(test)]
#[path = "../examples/common/plugin.rs"]
mod made_plugin;
pub mod main_window;
pub mod microphone;
pub mod microphones;
#[cfg(test)]
mod off_screen;
#[cfg(test)]
mod patience;
pub mod phones;
pub mod picker;
pub mod player;
pub mod plugins;
pub mod plugins_page;
pub mod programs;
mod qr;
pub mod reader;
pub mod report;
pub mod report_page;
mod saving;
pub mod score;
pub mod score_page;
pub mod scripts;
pub mod search_box;
pub mod settings_page;
mod shapes;
pub mod song_page;
pub mod speakers;
pub mod stage;
pub mod summary;
pub mod system;
pub mod tap_page;
pub mod theme;
mod title_bar;
pub mod updates;
pub mod words;
