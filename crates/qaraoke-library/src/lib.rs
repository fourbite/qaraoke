//! Folder scan, search, queue, per-song settings and storage.
//!
//! [`Library`] is for the interface thread. The files are read by a [`SongReader`] that the caller
//! hands in.

mod index;
mod keeper;
mod library;
mod queue;
mod scan;
mod song;
mod store;
mod watch;

pub use library::Library;
pub use queue::{Queue, QueueEntry};
pub use song::{News, ReadError, ScanProgress, Song, SongDetails, SongReader, SongSettings};
pub use store::OpenError;
