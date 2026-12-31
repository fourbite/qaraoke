//! Reads the words (`.lyr`) and times (`.cur`) of an NCN song.

use std::time::Duration;

use crate::{Encoding, LyricLine, Music, Part, Problem, Song, song::MAX_LYRIC_BYTES, text::name};

/// Times are counted in parts of a quarter note.
const PARTS_PER_QUARTER: u64 = 24;
/// Two bytes for each byte of the longest words, and the end mark.
pub(crate) const MAX_TIME_BYTES: usize = 2 * MAX_LYRIC_BYTES + 1;

/// Joins the three parts of a song. `code` is the name of its files, and the title when it has none.
pub(crate) fn read(
    music: Music,
    lyr: &[u8],
    cur: &[u8],
    encoding: Option<Encoding>,
    code: &str,
) -> Result<Song, Problem> {
    let lyr = lyr.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(lyr);
    let encoding = encoding.unwrap_or_else(|| Encoding::detect(lyr));
    let text = encoding.decode(lyr);
    let mut lines = text.lines();
    let title = lines.next().and_then(name);
    let artist = lines.next().and_then(name);
    // The musical key and an empty line.
    let words: Vec<_> = lines.skip(2).collect();
    if words.iter().all(|line| line.trim().is_empty()) {
        return Err(Problem::NoLyrics);
    }

    let numbers = read_numbers(cur);
    // One for each line and one for each letter in it.
    let needed: usize = words.iter().map(|line| 1 + line.chars().count()).sum();
    // The last number can stand in for a few. For more, the words would be out of time.
    if needed.saturating_sub(numbers.len()) > needed / 4 {
        return Err(Problem::CutOff(Part::Times));
    }
    let has_many_left = numbers.len().saturating_sub(needed) > numbers.len() / 4;

    let mut numbers = numbers.into_iter();
    let ticks_per_quarter = u64::from(music.ticks_per_quarter());
    let mut latest = 0;
    let mut lyrics = Vec::new();
    for line in words {
        // The number of the line itself, which is not the time of a letter.
        numbers.next();
        let letters = line.split_inclusive(|_: char| true).map(|letter| {
            latest = numbers.next().unwrap_or(latest).max(latest);
            // Multiplied first: some songs have ticks that 24 does not divide.
            let tick = u64::from(latest) * ticks_per_quarter / PARTS_PER_QUARTER;
            (music.time_at(tick), letter)
        });
        lyrics.extend(LyricLine::fitting(letters));
    }
    let last = lyrics.last().ok_or(Problem::NoLyrics)?.last_start();
    if are_mostly_behind(&lyrics, music.duration()) {
        return Err(Problem::WordsAfterMusic);
    }
    // Many songs have numbers that belong to nothing. Only words that stop too early are cut off.
    if has_many_left && !is_near_the_end(last, music.duration()) {
        return Err(Problem::CutOff(Part::Words));
    }
    Ok(Song {
        title: title.unwrap_or_else(|| code.to_owned()),
        artist,
        code: Some(code.to_owned()),
        lyrics,
        music,
        encoding,
    })
}

/// Reads the numbers of a `.cur` file, up to the end mark when there is one. Many whole songs have none.
fn read_numbers(cur: &[u8]) -> Vec<u16> {
    // An end mark of one byte is half a number, which is left out.
    let (pairs, _) = cur.as_chunks();
    let numbers = pairs.iter().map(|pair| u16::from_le_bytes(*pair));
    // Some programs write the end mark as a whole number.
    numbers.take_while(|number| *number != u16::MAX).collect()
}

/// Whether more than half of the letters are sung later than words can be. Such words never come.
fn are_mostly_behind(lyrics: &[LyricLine], music: Duration) -> bool {
    let letters = || lyrics.iter().flat_map(LyricLine::characters);
    let behind = letters().filter(|letter| letter.start > latest_end(music));
    behind.count() * 2 > letters().count()
}

/// Whether the last letter is sung in the last fifth of the music, or up to a tenth behind it.
fn is_near_the_end(last: Duration, music: Duration) -> bool {
    (music * 4 / 5..=latest_end(music)).contains(&last)
}

/// The latest time for words that belong to the music: a tenth behind its last note.
fn latest_end(music: Duration) -> Duration {
    music * 11 / 10
}

#[cfg(test)]
mod tests;
