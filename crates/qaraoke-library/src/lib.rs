//! Folder scan, search, favourites, history, singers, queue, per-song settings and storage.
//!
//! [`Library`] is for the interface thread. The files are read by a [`SongReader`] that the caller
//! hands in.

mod backup;
mod digest;
mod folder;
mod index;
mod keeper;
mod kept;
mod library;
mod lyrics;
mod night;
mod queue;
mod scan;
mod singers;
mod song;
mod store;
mod sync;
mod taste;
mod watch;

pub use backup::{Backup, BackupContents, BackupError, BackupOnItsWay};
pub use folder::Folder;
pub use index::Songs;
pub use library::Library;
pub use night::Night;
pub use queue::{Queue, QueueEntry};
pub use song::{News, ReadError, ScanProgress, Song, SongDetails, SongReader, SongSettings};
pub use store::OpenError;
pub use sync::{
    SyncContents, SyncFailure, SyncFile, SyncFound, SyncLeft, SyncOnItsWay, SyncTrouble, Synced,
    delete_everything, look,
};
pub use taste::{Now, SongList};
