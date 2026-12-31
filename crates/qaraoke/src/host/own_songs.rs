//! Saves a song that somebody made, as a new file in a folder of the library.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use gpui::{AppContext, Context};
use qaraoke_library::Library;
use qaraoke_song::{KeptWork, Language, LyricLine, NewKar, SongError, file_name};

use super::{Host, HostEvent};
use crate::tap_page::LAST;

/// A song to be saved.
pub struct OwnSong {
    /// The file that it was made from.
    pub music: PathBuf,
    /// The bytes of that, as they were when it was opened. Another file can be there by now.
    pub midi: Arc<[u8]>,
    /// How long its music is.
    pub length: Duration,
    pub title: String,
    pub artist: String,
    pub lyrics: Vec<LyricLine>,
    /// Where the work on it is kept, and what is there.
    pub setting: String,
    pub work: String,
}

impl OwnSong {
    /// Gives the new file.
    fn save(&self, folder: &Path) -> Result<PathBuf, SongError> {
        let artist = Some(self.artist.trim()).filter(|artist| !artist.is_empty());
        let path = folder.join(file_name(&self.title, artist));
        let mut texts = self.lyrics.iter().map(LyricLine::text);
        let new = NewKar {
            title: &self.title,
            artist,
            language: texts.find_map(Language::of),
            lyrics: &self.lyrics,
        };
        new.save(&self.midi, &path).map(|()| path)
    }
}

impl Host {
    /// The encoding that somebody chose for a song.
    pub fn encoding_of(&self, path: &Path) -> Option<String> {
        self.library()?.song_settings(path).encoding
    }

    /// The work in a setting of the page for words, for a file that has music of this length now.
    pub fn kept_work(&self, setting: &str, music: Duration) -> KeptWork {
        KeptWork::read(self.setting(setting).unwrap_or_default(), music)
    }

    /// The folders that can take a new song, and which one is the nearest to this file. The last one is the app's own,
    /// for somebody who has no other.
    pub fn folders_for(&self, file: &Path) -> (Vec<PathBuf>, usize) {
        let folders = self.folder_states().into_iter();
        let folders =
            folders.filter(|folder| folder.is_available && folder.path != self.demo_folder);
        let mut folders: Vec<_> = folders.map(|folder| folder.path).collect();
        folders.push(self.demo_folder.clone());
        let around = folders.iter().enumerate();
        let around = around.filter(|(_, folder)| file.starts_with(folder));
        let nearest = around.max_by_key(|(_, folder)| folder.components().count());
        let nearest = nearest.map_or(0, |(place, _)| place);
        (folders, nearest)
    }

    /// Whether this is the folder of the app itself.
    pub fn is_own_folder(&self, folder: &Path) -> bool {
        folder == self.demo_folder
    }

    /// Saves a song in the background, also when its page is closed meanwhile, and tells with
    /// [`HostEvent::SongSaved`]. It never writes over a file.
    pub fn save_song(&self, song: OwnSong, folder: PathBuf, cx: &mut Context<Self>) {
        let is_own = self.is_own_folder(&folder);
        let saved = cx.background_spawn(async move {
            // Only this one may not be there yet. Any other one is on a drive that is gone, and saving says so.
            if is_own {
                let _ = fs::create_dir_all(&folder);
            }
            let saved = song.save(&folder);
            (song, folder, saved)
        });
        cx.spawn(async move |this, cx| {
            let (song, folder, saved) = saved.await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(path) = &saved {
                    this.take_own_song(&song, &folder, path);
                }
                cx.emit(HostEvent::SongSaved(saved));
            });
        })
        .detach();
    }

    pub(crate) fn take_own_song(&mut self, song: &OwnSong, folder: &Path, path: &Path) {
        if let Some(meanwhile) = &mut self.meanwhile {
            meanwhile.made.push((folder.to_owned(), path.to_owned()));
        } else if let Some(library) = self.library() {
            take(library, folder, path);
        } // untested: without both, another Qaraoke took the library while a backup went in
        // What somebody changed since then is in no file yet, so the page has to find it under the old one.
        let mut kept = self.kept_work(&song.setting, song.length);
        if kept.of(song.length).is_some_and(|work| work != song.work) {
            return;
        }
        kept.put(song.length, "");
        self.set_setting(&song.setting, &kept.to_text());
        // The page goes on with the new file, unless it has another one by now.
        if self.setting(LAST) == song.music.to_str()
            && let Some(path) = path.to_str()
        {
            self.set_setting(LAST, path);
        }
    }
}

/// Brings a song that was saved into the library, and into every backup from now on.
pub(super) fn take(library: &Library, folder: &Path, song: &Path) {
    if !library.folders().iter().any(|one| one == folder) {
        library.add_folder(folder);
    }
    library.read_song(song);
    library.mark_made_here(song);
}
