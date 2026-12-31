//! Reads `.kar` files: MIDI files with the lyrics in text events.

use crate::{
    Encoding, LyricLine, MidiError, MusicFile, Part, Problem, Song,
    music::{MidiFile, Text, TextKind, TextTrack},
    song::MAX_LYRIC_BYTES,
    text::name,
};

/// Reads the bytes of a `.kar` file. `file_name` is the title when the file has none.
pub(crate) fn read(
    bytes: &[u8],
    encoding: Option<Encoding>,
    file_name: &str,
) -> Result<Song, Problem> {
    let MidiFile { music, texts } = MidiFile::read(bytes).map_err(Problem::Midi)?;
    let words = find_words(&texts).ok_or(Problem::NoLyrics)?;
    if !words.is_whole {
        return Err(Problem::CutOff(Part::Words));
    }
    let syllables: Vec<_> = words.syllables.iter().map(|text| text.bytes).collect();
    if syllables.iter().map(|bytes| bytes.len()).sum::<usize>() > MAX_LYRIC_BYTES {
        return Err(Problem::TooLarge);
    }

    let titles = titles(&texts);
    let encoding = encoding.unwrap_or_else(|| detect(&syllables, &titles));
    let (title, artist) = names(&titles, encoding, file_name);

    let lyrics: Vec<_> = split_lines(&words.syllables)
        .into_iter()
        .flat_map(|line| {
            let texts = encoding.decode_pieces(line.iter().map(|(_, bytes)| *bytes));
            let times = line.iter().map(|(tick, _)| music.time_at(*tick));
            LyricLine::fitting(times.zip(texts.iter().map(String::as_str)))
        })
        .map(|line| LyricLine {
            is_in_syllables: true,
            ..line
        })
        .collect();
    if lyrics.is_empty() {
        return Err(Problem::NoLyrics);
    }
    Ok(Song {
        title,
        artist,
        code: None,
        lyrics,
        music,
        encoding,
    })
}

/// Reads the bytes of any file with music. Words that cannot be read are left out.
pub(crate) fn read_any(
    bytes: &[u8],
    encoding: Option<Encoding>,
    file_name: &str,
) -> Result<MusicFile, MidiError> {
    if let Ok(song) = read(bytes, encoding, file_name) {
        return Ok(MusicFile {
            music: song.music,
            midi: bytes.to_vec(),
            title: song.title,
            artist: song.artist,
            lyrics: song.lyrics,
        });
    }
    let MidiFile { music, texts } = MidiFile::read(bytes)?;
    let titles = titles(&texts);
    let encoding = encoding.unwrap_or_else(|| detect(&[], &titles));
    let (title, artist) = names(&titles, encoding, file_name);
    Ok(MusicFile {
        music,
        midi: bytes.to_vec(),
        title,
        artist,
        lyrics: Vec::new(),
    })
}

fn titles<'a>(tracks: &[TextTrack<'a>]) -> Vec<&'a [u8]> {
    let texts = tracks.iter().flat_map(|track| &track.texts);
    texts
        .filter_map(|text| text.bytes.strip_prefix(b"@T"))
        .collect()
}

/// The title and the artist.
fn names(titles: &[&[u8]], encoding: Encoding, file_name: &str) -> (String, Option<String>) {
    let mut names = titles
        .iter()
        .filter_map(|title| name(&encoding.decode(title)));
    let title = names.next().unwrap_or_else(|| file_name.to_owned());
    (title, names.next())
}

/// The words say more than the titles, which some editors cut in the middle of a letter.
fn detect(syllables: &[&[u8]], titles: &[&[u8]]) -> Encoding {
    let words = syllables.concat();
    if words.is_ascii() {
        Encoding::detect(&titles.concat())
    } else {
        Encoding::detect(&words)
    }
}

struct Words<'a> {
    syllables: Vec<&'a Text<'a>>,
    is_whole: bool,
}

impl<'a> Words<'a> {
    fn new(track: &'a TextTrack, kind: TextKind) -> Self {
        let is_syllable = |text: &&Text| text.kind == kind && !text.bytes.starts_with(b"@");
        Self {
            syllables: track.texts.iter().filter(is_syllable).collect(),
            is_whole: track.is_whole,
        }
    }

    /// Comments are on the first tick, so a text there says nothing about the track.
    fn timed(&self) -> usize {
        let is_timed = |text: &&&Text| text.tick > 0 && !text.bytes.trim_ascii().is_empty();
        self.syllables.iter().filter(is_timed).count()
    }
}

/// Whether a track with this name is there for the words.
pub(crate) fn is_words(name: &[u8]) -> bool {
    name.trim_ascii().eq_ignore_ascii_case(b"words")
}

/// Takes one track only: a song for two singers can have the same words twice.
fn find_words<'a>(tracks: &'a [TextTrack]) -> Option<Words<'a>> {
    let named = tracks.iter().filter(|track| is_words(track.name));
    most_timed(named, TextKind::Text).or_else(|| {
        let mut texts = most_timed(tracks.iter(), TextKind::Text);
        if let Some(words) = &mut texts {
            words.syllables.retain(|text| text.tick > 0);
        }
        let lyrics = most_timed(tracks.iter(), TextKind::Lyric);
        // One stray event must not replace the words. The last one wins when both have the same number.
        texts.into_iter().chain(lyrics).max_by_key(Words::timed)
    })
}

fn most_timed<'a>(
    tracks: impl DoubleEndedIterator<Item = &'a TextTrack<'a>>,
    kind: TextKind,
) -> Option<Words<'a>> {
    tracks
        // The first one wins when two have the same number.
        .rev()
        .map(|track| Words::new(track, kind))
        .filter(|words| words.timed() > 0)
        .max_by_key(Words::timed)
}

/// Splits before decoding: the marks are the same in both encodings, and a letter that is cut off at
/// the end of a line cannot take one along.
fn split_lines<'a>(syllables: &[&Text<'a>]) -> Vec<Vec<(u64, &'a [u8])>> {
    let mut lines = Vec::new();
    let mut line = Vec::new();
    for text in syllables {
        let bytes = match text.bytes {
            [b'\\' | b'/', rest @ ..] => {
                lines.push(std::mem::take(&mut line));
                rest
            }
            bytes => bytes,
        };
        let mut pieces = bytes.split(|byte| matches!(byte, b'\r' | b'\n'));
        line.extend(pieces.next().map(|piece| (text.tick, piece)));
        for piece in pieces {
            lines.push(std::mem::replace(&mut line, vec![(text.tick, piece)]));
        }
    }
    lines.push(line);
    lines
}

#[cfg(test)]
mod tests;
