//! An example of a plugin. It reads the words of a `.lrc` file, and puts them on the music of the `.mid` file with the same
//! name.
//!
//! | In the file | |
//! |---|---|
//! | `[01:02.50]la la` | A line and when it starts. With several times in front, it is sung several times |
//! | `[01:02.50]<01:02.50>la <01:03.00>la` | The same with a time for each word |
//! | `[01:02.50]la [01:03.00]la` | Another way to write that |
//! | `[ti:...]`, `[ar:...]` | The title and the artist |
//! | `[offset:500]` | Everything is sung 500 milliseconds sooner, or later when the number is negative |
//!
//! The format has no official description. This is what most programs that write it agree on. It does not read times with
//! hours, UTF-16, or files whose lines end with CR alone.

#![deny(unsafe_code)]

use std::time::Duration;

use qaraoke_plugin::{Files, Language, LyricLine, NewKar, Reason, Song, read_text};

qaraoke_plugin::reader! {
    name: "LRC",
    version: env!("CARGO_PKG_VERSION"),
    by: "Qaraoke",
    page: "https://github.com/fourbite/qaraoke/blob/main/docs/plugins.md",
    opens: ["lrc"],
    with: ["mid"],
    read: read,
}

fn read(files: &Files) -> Result<Song, Reason> {
    let lrc = files.need("lrc")?;
    if lrc.starts_with(b"\xFF\xFE") || lrc.starts_with(b"\xFE\xFF") {
        return Err("the .lrc file is in UTF-16. Save it as UTF-8".into());
    }
    let text = read_text(lrc);
    let music = files.need("mid")?;
    let words = Words::read(&text);
    if words.lines.is_empty() {
        return Err("there are no words with times in the .lrc file".into());
    }
    let new = NewKar {
        title: words.title,
        artist: Some(words.artist),
        language: Language::of(&text),
        lyrics: &words.lines,
    };
    Ok(Song::Kar(new.bytes(music)?))
}

/// What a `.lrc` file says.
struct Words<'a> {
    /// Empty when the file does not say it, like the artist. The app then takes the name of the file.
    title: &'a str,
    artist: &'a str,
    /// In the order they are sung.
    lines: Vec<LyricLine>,
}

impl<'a> Words<'a> {
    fn read(text: &'a str) -> Self {
        let detail = |name| text.lines().find_map(|line| detail(line, name));
        let offset = detail("offset").and_then(|offset| offset.parse().ok());
        let offset = offset.unwrap_or(0);
        let mut lines: Vec<_> = text
            .lines()
            .flat_map(|line| sung(line, offset))
            .filter_map(LyricLine::new)
            .collect();
        // A line with several times stands where it is sung first.
        lines.sort_by_key(LyricLine::first_start);
        Self {
            title: detail("ti").unwrap_or_default(),
            artist: detail("ar").unwrap_or_default(),
            lines,
        }
    }
}

/// The text of `[name:text]`.
fn detail<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let (found, text) = line.trim().strip_prefix('[')?.split_once(':')?;
    let text = text.strip_suffix(']')?;
    found.eq_ignore_ascii_case(name).then_some(text.trim())
}

/// Each time that a line is sung, as pieces of text with their times.
fn sung(line: &str, offset: i64) -> Vec<Vec<(Duration, &str)>> {
    let mut times = Vec::new();
    let mut text = line.trim();
    while let Some((time, rest)) = leading_time(text, ['[', ']']) {
        times.push(moved(time, offset));
        text = rest.trim_start();
    }
    // The times of words are those of one place in the song.
    if let [start] = times[..] {
        return vec![words(text, start, offset)];
    }
    let whole = without_times(text);
    times
        .into_iter()
        .map(|start| whole.iter().map(|piece| (start, *piece)).collect())
        .collect()
}

/// Splits a text at its times. What stands in front of the first one starts with the line.
fn words(mut text: &str, start: Duration, offset: i64) -> Vec<(Duration, &str)> {
    let mut pieces = Vec::new();
    let mut latest = start;
    while let Some((piece, time, rest)) = next_time(text) {
        pieces.push((latest, piece));
        latest = moved(time, offset);
        text = rest;
    }
    pieces.push((latest, text));
    pieces
}

fn without_times(text: &str) -> Vec<&str> {
    let words = words(text, Duration::ZERO, 0);
    words.into_iter().map(|(_, piece)| piece).collect()
}

/// The text before the next `<...>` or `[...]` with a time, the time, and the text after it.
fn next_time(text: &str) -> Option<(&str, Duration, &str)> {
    text.match_indices(['<', '[']).find_map(|(at, _)| {
        let (piece, rest) = (&text[..at], &text[at..]);
        let time = leading_time(rest, ['<', '>']).or_else(|| leading_time(rest, ['[', ']']));
        let (time, rest) = time?;
        Some((piece, time, rest))
    })
}

/// The time between two marks at the start of a text, and what comes after them.
fn leading_time(text: &str, [open, close]: [char; 2]) -> Option<(Duration, &str)> {
    let (time, rest) = text.strip_prefix(open)?.split_once(close)?;
    Some((read_time(time)?, rest))
}

/// Reads `mm:ss`, `mm:ss.x`, `mm:ss.xx` or `mm:ss.xxx`. Some programs write a second `:` in the place of the dot.
fn read_time(text: &str) -> Option<Duration> {
    let (minutes, seconds) = text.trim().split_once(':')?;
    let (seconds, part) = seconds.split_once(['.', ':']).unwrap_or((seconds, "0"));
    // A number can also start with a sign, and that is no time.
    let is_number = |text: &&str| text.bytes().all(|byte| byte.is_ascii_digit());
    let number = |text| Some(text).filter(is_number)?.parse::<u32>().ok();
    let digits = u32::try_from(part.len())
        .ok()
        .filter(|digits| *digits <= 3)?;
    let part = number(part)? * 10_u32.pow(3 - digits);
    let seconds = u64::from(number(minutes)?) * 60 + u64::from(number(seconds)?);
    Some(Duration::from_secs(seconds) + Duration::from_millis(part.into()))
}

fn moved(time: Duration, offset: i64) -> Duration {
    let by = Duration::from_millis(offset.unsigned_abs());
    if offset > 0 {
        time.saturating_sub(by)
    } else {
        time.saturating_add(by)
    }
}

#[cfg(test)]
mod tests;
