//! Makes `.kar` files: the music of a file that is there, with words that other players can show too.

use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
};

use midly::{Format, Header, MetaMessage, Smf, Track, TrackEvent, TrackEventKind, num::u28};

use unicode_segmentation::UnicodeSegmentation;

use crate::{
    Encoding, LyricLine, MidiError, Music, Problem, SongError,
    files::{error, read_file, stem},
    kar,
    music::{MAX_BYTES, not_midi},
    text::name,
};

/// A `.kar` file to be made.
#[derive(Clone, Copy, Debug)]
pub struct NewKar<'a> {
    /// The `.mid` or `.kar` file with the music. Words that are in it are left out.
    pub music: &'a Path,
    pub title: &'a str,
    pub artist: Option<&'a str>,
    /// `None` when nobody knows.
    pub language: Option<Language>,
    /// In the order they are sung, with times in the music.
    pub lyrics: &'a [LyricLine],
}

/// What the words of a song are in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Thai,
    English,
}

impl Language {
    /// Thai has letters of its own. Which language other letters are, nobody can tell.
    pub fn of(text: &str) -> Option<Self> {
        let is_thai = |c| ('\u{0E01}'..='\u{0E5B}').contains(&c);
        text.contains(is_thai).then_some(Self::Thai)
    }
}

/// A name for the file of a song that every system takes.
pub fn file_name(title: &str, artist: Option<&str>) -> String {
    // Some systems have room for 255 bytes, and Thai letters have three.
    const LONGEST: usize = 200;
    const DEVICES: [&str; 6] = ["CON", "PRN", "AUX", "NUL", "COM", "LPT"];
    let names = [artist.and_then(name), name(title)];
    let whole = names.into_iter().flatten().collect::<Vec<_>>().join(" - ");
    let whole = whole.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
    let mut short = String::new();
    for character in whole.graphemes(true) {
        if short.len() + character.len() > LONGEST {
            break;
        }
        short += character;
    }
    // A name with a dot in front is out of sight, and Windows takes dots at the end away.
    let short = short.trim_matches(|c: char| c == '.' || c.is_whitespace());
    let first = short.split('.').next().unwrap_or_default().trim_end();
    let device = first.trim_end_matches(|c: char| c.is_ascii_digit());
    let is_device = DEVICES.iter().any(|name| name.eq_ignore_ascii_case(device));
    let start = if is_device || short.is_empty() {
        "_"
    } else {
        ""
    };
    format!("{start}{short}.kar")
}

impl NewKar<'_> {
    /// Makes the file, and never writes over one that is there: that gives
    /// [`Problem::Unreadable`] with [`AlreadyExists`](std::io::ErrorKind::AlreadyExists).
    pub fn save(&self, path: &Path) -> Result<(), SongError> {
        let midi = read_file(self.music, MAX_BYTES)?;
        let music =
            Music::from_midi(&midi).map_err(|midi| error(self.music, Problem::Midi(midi)))?;
        let title = name(self.title).unwrap_or_else(|| stem(path));
        let bytes = self
            .bytes(&midi, &music, &title)
            .map_err(|problem| error(path, problem))?;

        let failed = |e: io::Error| error(path, Problem::Unreadable(e.kind()));
        let mut file = File::create_new(path).map_err(failed)?;
        let written = file.write_all(&bytes).and_then(|()| file.sync_all());
        // untested: only a full or broken disk fails after the file was made
        if written.is_err() {
            let _ = fs::remove_file(path);
        }
        written.map_err(failed)
    }

    /// `music` is what is read from `midi`.
    pub(crate) fn bytes(
        &self,
        midi: &[u8],
        music: &Music,
        title: &str,
    ) -> Result<Vec<u8>, Problem> {
        let old = Smf::parse(midi).map_err(|error| Problem::Midi(not_midi(error)))?;
        let texts = self.texts(music, title);
        let words = texts
            .iter()
            .map(|(tick, text)| (*tick, MetaMessage::Text(text.as_bytes())));
        let words = std::iter::once((0, MetaMessage::TrackName(b"Words"))).chain(words);

        let mut new = Smf::new(Header::new(Format::Parallel, old.header.timing));
        for track in &old.tracks {
            new.tracks.extend(without_words(track)?);
        }
        let words = words.map(|(tick, message)| (tick, TrackEventKind::Meta(message)));
        new.tracks.push(track(words.collect())?);

        let mut bytes = Vec::new();
        // The only thing that can be wrong is the number of tracks.
        new.write_std(&mut bytes).map_err(|_| Problem::TooLarge)?;
        // A file that does not open is found out now, and not when somebody wants to sing.
        kar::read(&bytes, Some(Encoding::Utf8), title)?;
        Ok(bytes)
    }

    /// The details and the syllables, each with its tick.
    fn texts(&self, music: &Music, title: &str) -> Vec<(u64, String)> {
        let language = self.language.map(|language| match language {
            Language::Thai => "@LTHAI".to_owned(),
            Language::English => "@LENGL".to_owned(),
        });
        let artist = self.artist.and_then(name);
        let details = ["@KMIDI KARAOKE FILE".to_owned(), "@V0100".to_owned()]
            .into_iter()
            .chain(language)
            .chain([format!("@T{title}")])
            .chain(artist.map(|artist| format!("@T{artist}")));
        let mut texts: Vec<_> = details.map(|text| (0, text)).collect();

        let mut latest = 0;
        for (number, line) in self.lyrics.iter().enumerate() {
            let mut mark = if number == 0 { "\\" } else { "/" };
            for syllable in line.characters().chunk_by(|a, b| a.start == b.start) {
                let end = syllable[syllable.len() - 1].bytes.end;
                let text = &line.text()[syllable[0].bytes.start..end];
                if mark.is_empty() && text.starts_with(['@', '/', '\\']) {
                    // A control character is not shown, and keeps this from being a mark.
                    mark = "\t";
                }
                latest = latest.max(music.tick_at(syllable[0].start));
                texts.push((latest, format!("{mark}{text}")));
                mark = "";
            }
        }
        texts
    }
}

/// Leaves out what a player could take for the words. Gives `None` when the track was only there for them.
fn without_words<'a>(events: &Track<'a>) -> Result<Option<Track<'a>>, Problem> {
    let is_for_words = events.iter().any(|event| is_words_name(event.kind));
    let mut tick = 0;
    let mut kept = Vec::new();
    for event in events {
        tick += u64::from(event.delta.as_int());
        if !is_old_word(tick, event.kind, is_for_words) {
            kept.push((tick, event.kind));
        }
    }
    if is_for_words && kept.iter().all(|(_, kind)| *kind == END) {
        return Ok(None);
    }
    track(kept).map(Some)
}

fn is_words_name(kind: TrackEventKind) -> bool {
    matches!(kind, TrackEventKind::Meta(MetaMessage::TrackName(name)) if kar::is_words(name))
}

fn is_old_word(tick: u64, kind: TrackEventKind, is_in_words: bool) -> bool {
    match kind {
        TrackEventKind::Meta(MetaMessage::Lyric(_)) => true,
        // Comments are on the first tick.
        TrackEventKind::Meta(MetaMessage::Text(text)) => {
            is_in_words || tick > 0 || text.starts_with(b"@")
        }
        kind => is_words_name(kind),
    }
}

const END: TrackEventKind = TrackEventKind::Meta(MetaMessage::EndOfTrack);

/// Takes the events in tick order.
fn track(mut events: Vec<(u64, TrackEventKind<'_>)>) -> Result<Track<'_>, Problem> {
    if events.iter().all(|(_, kind)| *kind != END) {
        let last = events.last().map_or(0, |(tick, _)| *tick);
        events.push((last, END));
    }
    let mut last = 0;
    let events = events.into_iter().map(|(tick, kind)| {
        let delta = u32::try_from(tick - last).ok().and_then(u28::try_from);
        last = tick;
        // At any usual tempo, this is a silence of days.
        let delta = delta.ok_or(Problem::Midi(MidiError::TooLong))?;
        Ok(TrackEvent { delta, kind })
    });
    events.collect()
}

#[cfg(test)]
mod tests;
