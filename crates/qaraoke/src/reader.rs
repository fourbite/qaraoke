//! Reads the songs, for the library and to sing them.

mod plugins;

use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use qaraoke_engine::guess_melody;
use qaraoke_library::{ReadError, SongDetails, SongReader};
use qaraoke_plugins::Failure;
use qaraoke_song::{
    Channel, Encoding, MidiError, MusicFile, Part, Problem, Song, SongError, SongFiles, SongFinder,
};

pub use plugins::{Fault, Plugins, SAYS};

/// How much of the lyrics the search keeps for one song, in bytes. A long song in Thai has less than this. The
/// lyrics of all songs are in memory, so a file with much more must not fill it.
const MAX_LYRICS: usize = 16 * 1024;

/// Reads `.kar` and NCN songs, and what the plugins that are on can read.
#[derive(Default)]
pub struct Reader {
    finder: RefCell<SongFinder>,
    plugins: Plugins,
}

impl Reader {
    pub fn new(plugins: Plugins) -> Self {
        Self {
            plugins,
            ..Self::default()
        }
    }
}

impl SongReader for Reader {
    fn scan_starts(&self) {
        self.finder.take();
    }

    fn files(&self, path: &Path) -> Option<Result<Vec<PathBuf>, ReadError>> {
        let finder = &mut self.finder.borrow_mut();
        if let Some(plugin) = self.plugins.reader_of(path) {
            return Some(plugin.files(path, finder).map_err(read_error));
        }
        match finder.find(path) {
            Ok(SongFiles::Kar(kar)) => Some(Ok(vec![kar])),
            Ok(SongFiles::Ncn { mid, lyr, cur }) => Some(Ok(vec![mid, lyr, cur])),
            Err(error) if error.problem == Problem::NotASong => None,
            // The music of a song that a plugin reads is not an NCN song without its words.
            Err(SongError {
                problem: Problem::Missing(_),
                ..
            }) if self.plugins.is_part(path, finder) => None,
            Err(error) => Some(Err(read_error(error.into()))),
        }
    }

    fn helper(&self, path: &Path) -> Option<String> {
        let plugin = self.plugins.reader_of(path);
        plugin.map(|plugin| plugin.hash.clone())
    }

    fn read(
        &self,
        path: &Path,
        helper: Option<&str>,
        encoding: Option<&str>,
    ) -> Result<SongDetails, ReadError> {
        let finder = &mut self.finder.borrow_mut();
        let encoding = encoding.and_then(encoding_named);
        let plugin = self.plugins.reader_of(path);
        if plugin.as_ref().map(|plugin| plugin.hash.as_str()) != helper {
            return Err(ReadError::Cancelled);
        }
        let song = match plugin {
            Some(plugin) => plugin.scan(path, encoding, finder),
            None => read_ours(path, encoding, finder),
        };
        let song = song.map_err(read_error)?;
        Ok(SongDetails {
            lyrics: lyrics(&song),
            title: song.title,
            artist: song.artist,
            code: song.code,
        })
    }
}

/// The words of a song, each of its lines on one line.
fn lyrics(song: &Song) -> String {
    let mut text = String::new();
    for line in song.lyrics.iter().map(|line| line.text()) {
        if text.len() + line.len() >= MAX_LYRICS {
            break;
        }
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(line);
    }
    text
}

/// Why a song does not open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    File(Problem),
    Plugin(Fault),
}

impl From<Problem> for Unread {
    fn from(problem: Problem) -> Self {
        Self::File(problem)
    }
}

impl Unread {
    /// Whether the song may open later, without a change of its files.
    pub fn is_away(self) -> bool {
        matches!(
            self,
            Self::File(Problem::Unreadable(_)) | Self::Plugin(Fault::Off | Fault::NoFreeMemory)
        )
    }
}

/// The same with what the plugin says about the file, which must not go into the log.
#[derive(Debug, PartialEq, Eq)]
struct NotRead {
    why: Unread,
    said: String,
}

impl From<Unread> for NotRead {
    fn from(why: Unread) -> Self {
        let said = String::new();
        Self { why, said }
    }
}

impl From<Problem> for NotRead {
    fn from(problem: Problem) -> Self {
        Unread::File(problem).into()
    }
}

impl From<SongError> for NotRead {
    fn from(error: SongError) -> Self {
        error.problem.into()
    }
}

impl From<Failure> for NotRead {
    fn from(failure: Failure) -> Self {
        let why = Unread::Plugin(Fault::from(&failure));
        let said = match failure {
            Failure::Refused(text) => plugins::plain(&text),
            _ => String::new(),
        };
        Self { why, said }
    }
}

/// Somebody waits for a song. When this is dropped, nobody does, and a plugin that still reads it ends soon.
#[derive(Default)]
pub struct Wanted(Arc<AtomicBool>);

impl Wanted {
    /// For the thread that reads.
    pub fn cancelled(&self) -> Arc<AtomicBool> {
        self.0.clone()
    }
}

impl Drop for Wanted {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Reads all of one song, to sing it. It can take long when a plugin reads it, but ends soon after `cancelled` becomes
/// true.
pub fn read_song(
    path: &Path,
    encoding: Option<&str>,
    plugins: &Plugins,
    cancelled: &Arc<AtomicBool>,
) -> Result<(Song, Melody), Unread> {
    let finder = &mut SongFinder::default();
    let encoding = encoding.and_then(encoding_named);
    let song = match plugins.reader_of(path) {
        Some(plugin) => plugin.read(path, encoding, finder, cancelled),
        None => read_ours(path, encoding, finder),
    };
    let song = song.map_err(|error| error.why)?;
    let melody = Melody::find(&song);
    Ok((song, melody))
}

/// Reads a `.kar` or an NCN song.
fn read_ours(
    path: &Path,
    encoding: Option<Encoding>,
    finder: &mut SongFinder,
) -> Result<Song, NotRead> {
    let files = finder.find(path).map_err(|error| match error.problem {
        // It was a song once, or nobody would ask for it.
        Problem::NotASong => Failure::Cancelled.into(),
        problem => NotRead::from(problem),
    })?;
    Ok(files.read(encoding)?)
}

/// Reads a file to put words on its music, or to correct them.
pub fn read_music(path: &Path, encoding: Option<&str>) -> Result<MusicFile, SongError> {
    MusicFile::open(path, encoding.and_then(encoding_named))
}

/// The channels that can be the guide melody of a song.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Melody {
    /// The one that fits the words. Many songs have none.
    pub guess: Option<Channel>,
    /// Every one with notes, except the drums.
    pub channels: Vec<Channel>,
}

impl Melody {
    fn find(song: &Song) -> Self {
        let characters = song.lyrics.iter().flat_map(|line| line.characters());
        let syllables: Vec<_> = characters.map(|character| character.start).collect();
        let has_notes = |channel: &Channel| {
            let mut events = song.music.events().iter();
            events.any(|event| event.channel == *channel && event.message.is_note())
        };
        let channels = Channel::all().filter(|channel| *channel != Channel::DRUMS);
        Self {
            guess: guess_melody(&song.music, &syllables),
            channels: channels.filter(has_notes).collect(),
        }
    }
}

/// Every encoding that the user can choose, as the settings of a song have it.
pub const ENCODINGS: [&str; 2] = ["utf-8", "windows-874"];

/// The encoding as the settings of a song have it. One that is not known is left to the guess.
fn encoding_named(name: &str) -> Option<Encoding> {
    match name {
        "utf-8" => Some(Encoding::Utf8),
        "windows-874" => Some(Encoding::Windows874),
        _ => None,
    }
}

/// A file that cannot be read this time says nothing about the song, so the library must not take it
/// for a broken one.
fn read_error(NotRead { why, said }: NotRead) -> ReadError {
    let reason = reason(why).to_owned();
    match why {
        Unread::File(Problem::Unreadable(_)) | Unread::Plugin(Fault::NoFreeMemory) => {
            ReadError::Unreadable(reason)
        }
        Unread::Plugin(Fault::Off) => ReadError::Cancelled,
        _ if !said.is_empty() => ReadError::Broken(format!("{SAYS}{said}")),
        _ => ReadError::Broken(reason),
    }
}

/// A short code for the library to keep. [`crate::words::reason`] has its text.
pub fn reason(why: Unread) -> &'static str {
    match why {
        Unread::File(problem) => reason_of_file(problem),
        Unread::Plugin(fault) => reason_of_plugin(fault),
    }
}

fn reason_of_plugin(fault: Fault) -> &'static str {
    match fault {
        Fault::Off => "plugin-off",
        Fault::TooManySteps => "plugin-steps",
        Fault::TooMuchMemory => "plugin-memory",
        Fault::NoFreeMemory => "no-free-memory",
        Fault::Stopped => "plugin-stopped",
        Fault::BadAnswer => "plugin-answer",
        Fault::BadSong => "plugin-song",
        Fault::Refused => "plugin-refused",
    }
}

fn reason_of_file(problem: Problem) -> &'static str {
    match problem {
        Problem::NotASong => "not-a-song",
        Problem::Unreadable(_) => "unreadable",
        Problem::TooLarge => TOO_LARGE,
        Problem::Midi(error) => midi_reason(error),
        Problem::NoLyrics => "no-lyrics",
        Problem::Missing(part) => of_part(part, "words-missing", "times-missing"),
        Problem::CutOff(part) => of_part(part, "words-cut-off", "times-cut-off"),
    }
}

fn of_part(part: Part, words: &'static str, times: &'static str) -> &'static str {
    match part {
        Part::Words => words,
        Part::Times => times,
    }
}

const TOO_LARGE: &str = "too-large";

fn midi_reason(error: MidiError) -> &'static str {
    match error {
        MidiError::TooLarge | MidiError::TooLong => TOO_LARGE,
        MidiError::CutOff => "music-cut-off",
        MidiError::NotMidi(_) => "not-midi",
        MidiError::FrameTiming | MidiError::ManySongs => "midi-kind",
        MidiError::NoNotes => "no-notes",
    }
}

#[cfg(test)]
mod tests;
