//! Reads the words (`.lyr`) and times (`.cur`) of an NCN song.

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

    let mut numbers = read_numbers(cur, &words)?.into_iter();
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
    if lyrics.is_empty() {
        return Err(Problem::NoLyrics);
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

/// Reads the numbers of a `.cur` file: one for each line and one for each letter in it.
fn read_numbers(cur: &[u8], words: &[&str]) -> Result<Vec<u16>, Problem> {
    let (pairs, rest) = cur.as_chunks();
    let mut numbers: Vec<_> = pairs.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    // Some programs write the end mark as a whole number.
    let end = numbers.iter().position(|number| *number == u16::MAX);
    let is_whole = end.is_some() || rest == [0xFF];
    numbers.truncate(end.unwrap_or(numbers.len()));

    let needed: usize = words.iter().map(|line| 1 + line.chars().count()).sum();
    let missing = needed.saturating_sub(numbers.len());
    // The last number can stand in for a few. For more, the words would be out of time.
    if missing > needed / 4 || (missing > 0 && !is_whole) {
        return Err(Problem::CutOff(Part::Times));
    }
    // A few numbers without a letter do no harm, but so many mean that words are missing.
    if numbers.len().saturating_sub(needed) > numbers.len() / 4 {
        return Err(Problem::CutOff(Part::Words));
    }
    Ok(numbers)
}

#[cfg(test)]
mod tests;
