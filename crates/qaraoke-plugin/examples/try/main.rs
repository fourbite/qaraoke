//! Prints what Qaraoke reads from a song through a plugin, or why it does not.
//!
//! `cargo run --release -p qaraoke-plugin --example try -- reader.wasm song.lrc`

use std::{
    error::Error,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::atomic::AtomicBool,
    time::Instant,
};

use qaraoke_plugins::{Failure, Files, MAX_MEMORY, MAX_STEPS, Plugin, Refusal};
use qaraoke_song::{LyricLine, Problem, Song, SongFiles};

#[path = "../../../qaraoke/src/words/reasons.rs"]
mod reasons;

fn main() -> ExitCode {
    let paths: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [plugin, song] = &paths[..] else {
        eprintln!("give the .wasm file of a plugin, and a song");
        return ExitCode::FAILURE;
    };
    match report(plugin, song) {
        Ok((text, is_read)) => {
            print!("{text}");
            if is_read {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// Gives the text, and whether the song was read. It is an error when the plugin was not even asked.
fn report(plugin: &Path, song: &Path) -> Result<(String, bool), Box<dyn Error>> {
    let plugin = open(plugin)?;
    let plugin = Plugin::new(&plugin).map_err(|refusal| refused(&refusal))?;
    let files = files(&plugin, song)?;
    let parts: Vec<_> = files
        .iter()
        .map(|(name, file)| (&**name, &**file))
        .collect();

    let start = Instant::now();
    let reading = plugin.read(&parts, &AtomicBool::new(false));
    let time = start.elapsed();
    let answer = match reading.result {
        Ok(files) => read(&files, song)?.map_err(|problem| reason_of_song(problem)),
        Err(failure) => Err(reason_of_plugin(&failure)),
    };

    let is_read = answer.is_ok();
    let mut text = answer.map_or_else(
        |reason| format!("Not read: {}\n", plain(&reason)),
        |song| show(&song),
    );
    let most = MAX_MEMORY / 1024 / 1024;
    let memory = reading.memory as f64 / 1024.0 / 1024.0;
    writeln!(text, "Steps:    {} of {MAX_STEPS}", reading.steps)?;
    writeln!(text, "Memory:   {memory:.1} of {most} MB")?;
    writeln!(text, "Time:     {:.1} ms", time.as_secs_f64() * 1000.0)?;
    Ok((text, is_read))
}

fn open(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| format!("{}: {error}", path.display()))
}

/// The song and the files beside it that the plugin wants, each with its ending. One that is not there is left out, as in
/// the app.
fn files(plugin: &Plugin, song: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let about = plugin.about();
    let ending = song.extension().unwrap_or_default().to_string_lossy();
    let ending = ending.to_ascii_lowercase();
    if !about.opens.contains(&ending) {
        let opens = plain(&about.opens.join(", "));
        return Err(format!("this plugin opens {opens}, and not this file"));
    }
    let mut files = vec![(ending, open(song)?)];
    for ending in &about.with {
        let path = song.with_extension(ending);
        if path.exists() {
            files.push((ending.clone(), open(&path)?));
        }
    }
    Ok(files)
}

/// Goes through the same readers as every other song, which open files.
fn read(files: &Files, song: &Path) -> Result<Result<Song, Problem>, Box<dyn Error>> {
    let folder = Folder::new()?;
    // Without a title in it, the name of the file is the title.
    let path = folder.0.join(song.file_name().unwrap_or_default());
    let add = |ending, bytes| -> std::io::Result<PathBuf> {
        let path = path.with_extension(ending);
        fs::write(&path, bytes)?;
        Ok(path)
    };
    let files = match files {
        Files::Kar(kar) => SongFiles::Kar(add("kar", kar)?),
        Files::Ncn { mid, lyr, cur } => SongFiles::Ncn {
            mid: add("mid", mid)?,
            lyr: add("lyr", lyr)?,
            cur: add("cur", cur)?,
        },
    };
    Ok(files.read(None).map_err(|error| error.problem))
}

/// A folder that is gone after its use.
struct Folder(PathBuf);

impl Folder {
    fn new() -> std::io::Result<Self> {
        use std::sync::atomic::{AtomicU32, Ordering};
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("qaraoke-try-{}-{number}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        // Never one that somebody else made.
        fs::create_dir(&folder)?;
        Ok(Self(folder))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn show(song: &Song) -> String {
    let artist = song.artist.as_deref().unwrap_or("-");
    let lines: String = song.lyrics.iter().map(show_line).collect();
    format!(
        "Title:    {}\nArtist:   {}\n{lines}",
        plain(&song.title),
        plain(artist)
    )
}

/// The time of the line in seconds, and one in front of every other piece that has its own.
fn show_line(line: &LyricLine) -> String {
    let pieces = line.characters().chunk_by(|a, b| a.start == b.start);
    let pieces = pieces.enumerate().map(|(number, piece)| {
        let text = plain(&line.text()[piece[0].bytes.start..piece[piece.len() - 1].bytes.end]);
        let start = piece[0].start.as_secs_f64();
        if number == 0 {
            format!("{start:8.2}  {text}")
        } else {
            format!("[{start:.2}]{text}")
        }
    });
    format!("{}\n", pieces.collect::<String>())
}

/// What the app says for a code, in English.
fn words(code: &str) -> Option<&'static str> {
    let known = reasons::REASONS.iter().find(|(known, ..)| *known == code);
    known.map(|(.., english)| *english)
}

/// The text of the app, with what it does not say in brackets.
fn reason_of_song(problem: Problem) -> String {
    let words = words(problem.code()).unwrap_or("Cannot read it");
    format!("{words} ({problem})")
}

fn reason_of_plugin(failure: &Failure) -> String {
    let words = words(failure.code()).unwrap_or("Cannot read it");
    let detail = match failure {
        // The app shows this in the place of its own text.
        Failure::Refused(reason) => return format!("Plugin: {reason}"),
        Failure::OutsideMemory => "the place of the file or of the answer is not in its memory",
        Failure::TooLong => "the answer is too long",
        Failure::WrongParts => "the answer is not one kar, not mid, lyr and cur, and not an error",
        _ => return words.to_owned(),
    };
    format!("{words} ({detail})")
}

/// Why the file is no plugin, for the person who makes it.
fn refused(refusal: &Refusal) -> String {
    let reason = match refusal {
        Refusal::TooLarge => "it has more than 16 MB",
        Refusal::NotWebAssembly => "it is not WebAssembly, or its end is missing",
        Refusal::TooMuchCode => "it has more than 1 MB of code. Try to compile it with --release",
        Refusal::Unsupported => {
            "it is broken, needs a feature that is not there, has a start function or has far too many functions"
        }
        Refusal::NoSection => "it has no section with the name qaraoke",
        Refusal::BadSection => "its section is not as docs/plugins.md says",
        Refusal::OtherApi(api) => &format!("it is made for API {api}"),
        Refusal::OpensOurs(ending) => {
            &format!("it opens .{ending} files, which Qaraoke reads itself")
        }
        Refusal::Imports => "it wants something from outside",
        Refusal::Missing(name) => &format!("{name} is missing, or of another kind"),
        Refusal::CannotStart => "it wants too much memory from the start",
    };
    format!("This is no plugin: {reason}")
}

/// A text of a plugin or a song without what could change more in a terminal than its own place. Such characters are shown
/// by their numbers.
fn plain(text: &str) -> String {
    let show = |letter: char| match letter {
        // Letters and the marks on them, also those that are escaped below only because they need a letter in front.
        _ if letter.is_alphanumeric() || is_thai(letter) => letter.to_string(),
        '"' | '\'' | '\\' => letter.to_string(),
        _ => letter.escape_debug().collect(),
    };
    text.chars().map(show).collect()
}

fn is_thai(letter: char) -> bool {
    ('\u{0E01}'..='\u{0E5B}').contains(&letter)
}

#[cfg(test)]
#[allow(dead_code)]
#[path = "../../../qaraoke-plugins/src/test_plugins.rs"]
mod test_plugins;
#[cfg(test)]
mod tests;
