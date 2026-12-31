//! Makes `.kar` files: music that is there, with words that other players can show too.

use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
    time::Duration,
};

use unicode_segmentation::UnicodeSegmentation;

use crate::{
    Encoding, LyricLine, Music, Problem, SongError,
    files::{error, read_file, stem},
    kar,
    music::{MAX_BYTES, TempoMap},
    text::name,
    tracks::{self, END, LYRIC, META, NAME, NewTrack, RawEvent, RawEvents, TEMPO, TEXT},
};

/// What a new `.kar` file has besides its music.
#[derive(Clone, Copy, Debug)]
pub struct NewKar<'a> {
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
    /// Makes the file from the music of a `.mid` or `.kar` file, whose own words are left out. Without a title, the name of
    /// the new file is its title.
    ///
    /// It never writes over a file that is there: that gives [`Problem::Unreadable`] with
    /// [`AlreadyExists`](std::io::ErrorKind::AlreadyExists).
    ///
    /// The words were made for music of this length. When the file has other music by now, there is no new one, and that
    /// gives [`Problem::OtherMusic`].
    ///
    /// This is for the app. A plugin has no files, and takes [`bytes`](Self::bytes).
    pub fn save(&self, music: &Path, length: Duration, path: &Path) -> Result<(), SongError> {
        let midi = read_file(music, MAX_BYTES)?;
        let now = Music::from_midi(&midi).map_err(|midi| error(music, Problem::Midi(midi)))?;
        if now.duration() != length {
            return Err(error(music, Problem::OtherMusic));
        }
        let title = &name(self.title).unwrap_or_else(|| stem(path));
        let bytes = NewKar { title, ..*self }
            .bytes_that_open(&midi)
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

    /// The same as bytes. A file that does not open is found out now, and not when somebody wants to sing.
    pub(crate) fn bytes_that_open(&self, midi: &[u8]) -> Result<Vec<u8>, Problem> {
        let bytes = self.bytes(midi)?;
        kar::read(&bytes, Some(Encoding::Utf8), self.title)?;
        Ok(bytes)
    }

    /// The bytes of the file, for whoever has the music as bytes too. This finds only the problems that are in its way:
    /// whether the music can be played and the words are sung is known when the file is read.
    ///
    /// Without a title it has no artist either, because the first name in a file is its title. A reader then takes the
    /// name of the file.
    pub fn bytes(&self, midi: &[u8]) -> Result<Vec<u8>, Problem> {
        if midi.len() > MAX_BYTES {
            return Err(Problem::TooLarge);
        }
        let (ticks_per_quarter, old) = tracks::open(midi).map_err(Problem::Midi)?;
        let mut tempos = Vec::new();
        let mut new = Vec::new();
        for track in old {
            new.extend(without_words(track, &look(track, &mut tempos))?);
        }
        tempos.sort_by_key(|(tick, _)| *tick);

        let mut words = NewTrack::default();
        words.push(RawEvent::meta(0, NAME, b"Words"))?;
        for (tick, text) in self.texts(&TempoMap::new(ticks_per_quarter, &tempos)) {
            words.push(RawEvent::meta(tick, TEXT, text.as_bytes()))?;
        }
        new.push(words);
        tracks::write(ticks_per_quarter, new)
    }

    /// The details and the syllables, each with its tick.
    fn texts(&self, tempo: &TempoMap) -> Vec<(u64, String)> {
        let language = self.language.map(|language| match language {
            Language::Thai => "@LTHAI".to_owned(),
            Language::English => "@LENGL".to_owned(),
        });
        let title = name(self.title);
        let artist = title.as_ref().and(self.artist).and_then(name);
        let details = ["@KMIDI KARAOKE FILE".to_owned(), "@V0100".to_owned()]
            .into_iter()
            .chain(language)
            .chain(
                title
                    .into_iter()
                    .chain(artist)
                    .map(|name| format!("@T{name}")),
            );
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
                latest = latest.max(tempo.tick_at(syllable[0].start));
                texts.push((latest, format!("{mark}{text}")));
                mark = "";
            }
        }
        texts
    }
}

/// What a track has that matters for its words.
#[derive(Default)]
struct Found {
    is_for_words: bool,
    has_words: bool,
    has_end: bool,
}

/// Goes through a track once, and adds the changes of the tempo, each with its tick.
fn look(track: &[u8], tempos: &mut Vec<(u64, u32)>) -> Found {
    let mut found = Found::default();
    for event in RawEvents::new(track).filter(|event| event.status == META) {
        match (event.kind, event.data) {
            (NAME, name) if kar::is_words(name) => found.is_for_words = true,
            (END, _) => found.has_end = true,
            (TEMPO, [a, b, c, ..]) => {
                tempos.push((event.tick, u32::from_be_bytes([0, *a, *b, *c])));
            }
            _ => {}
        }
        found.has_words = found.has_words || is_old_word(&event, false);
    }
    found
}

/// Leaves out what a player could take for the words. Gives `None` when the track was only there for them.
fn without_words(track: &[u8], found: &Found) -> Result<Option<NewTrack>, Problem> {
    // Nearly all notes are in tracks like this.
    if found.has_end && !found.has_words {
        return Ok(Some(NewTrack::copy(track)));
    }
    let mut new = NewTrack::default();
    let mut has_more = false;
    for event in RawEvents::new(track).filter(|event| !is_old_word(event, found.is_for_words)) {
        has_more = has_more || !event.is_meta(END);
        new.push(event)?;
    }
    Ok((has_more || !found.is_for_words).then_some(new))
}

fn is_old_word(event: &RawEvent, is_in_words: bool) -> bool {
    if event.status != META {
        return false;
    }
    match event.kind {
        LYRIC => true,
        // Comments are on the first tick.
        TEXT => is_in_words || event.tick > 0 || event.data.starts_with(b"@"),
        NAME => kar::is_words(event.data),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
