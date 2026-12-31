use super::*;
use crate::test_plugins::{ABOUT, MEMORY, SPACE, quoted, read_call, section, text_with, wasm};

const LRC: &[u8] = include_bytes!("../../lrc/song.lrc");
const MID: &[u8] = include_bytes!("../../lrc/song.mid");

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

/// Tries a plugin on the test song.
fn try_plugin(plugin: &[u8]) -> Result<(String, bool), String> {
    let folder = Folder::new().unwrap();
    let add = |name: &str, bytes| {
        let path = folder.0.join(name);
        fs::write(&path, bytes).unwrap();
        path
    };
    add("Some song.mid", MID);
    let (plugin, song) = (add("a.wasm", plugin), add("Some song.lrc", LRC));
    report(&plugin, &song).map_err(|error| error.to_string())
}

/// The first line for a song that is not read.
fn not_read(plugin: &[u8]) -> String {
    let (text, is_read) = try_plugin(plugin).unwrap();
    assert!(!is_read, "{text}");
    let first = text.lines().next().unwrap();
    first.strip_prefix("Not read: ").unwrap().to_owned()
}

fn reader(body: &str) -> Vec<u8> {
    wasm(&text_with(&[MEMORY, SPACE, &read_call(body)]))
}

/// A plugin that always gives these parts back.
fn answering(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let mut answer = Vec::new();
    for (name, content) in parts {
        answer.push(name.len() as u8);
        answer.extend(name.as_bytes());
        answer.extend((content.len() as u32).to_le_bytes());
        answer.extend(*content);
    }
    let data = format!("(data (i32.const 0) {})", quoted(&answer));
    let read = read_call(&format!("i64.const {}", answer.len()));
    wasm(&text_with(&[MEMORY, SPACE, &data, &read]))
}

#[test]
fn a_song_is_shown_with_its_times() {
    let lyr = "ชื่อเพลง\r\n\r\n\r\n\r\nกขค".as_bytes();
    // A number for the line, and one for each letter: 24 are a beat of half a second.
    let cur = [0, 48, 48, 96].map(|number: u8| [number, 0]).concat();
    let (text, is_read) =
        try_plugin(&answering(&[("cur", &cur), ("mid", MID), ("lyr", lyr)])).unwrap();
    assert!(is_read);
    let (song, numbers) = text.split_once("Steps:").unwrap();
    assert_eq!(song, "Title:    ชื่อเพลง\nArtist:   -\n    1.00  กข[2.00]ค\n");
    assert!(numbers.contains(" of 200000000\nMemory:   0.1 of 64 MB\nTime:     "));
}

#[test]
fn each_failure_has_the_text_of_the_app() {
    for (body, reason) in [
        (
            "(loop $again (br $again)) unreachable",
            "The plugin took too long",
        ),
        (
            "(drop (memory.grow (i32.const 1023))) i64.const 0",
            "The plugin ran out of memory",
        ),
        ("unreachable", "The plugin stopped at this file"),
        (
            "i64.const 0",
            "The plugin gave back no song (the answer is not one kar, not mid, lyr and cur, and not an error)",
        ),
        (
            "i64.const 9999999",
            "The plugin gave back no song (the place of the file or of the answer is not in its memory)",
        ),
        (
            "(drop (memory.grow (i32.const 100))) i64.const 6000000",
            "The plugin gave back no song (the answer is too long)",
        ),
    ] {
        assert_eq!(not_read(&reader(body)), reason);
    }
}

#[test]
fn a_song_that_does_not_open_has_the_text_of_the_app() {
    let reason = not_read(&answering(&[("kar", MID)]));
    let expected = "The plugin's song is damaged (the song has no timed words)";
    assert_eq!(reason, expected);
}

#[test]
fn a_reason_cannot_change_the_terminal() {
    let reason = "ไม่มีเวลาที่นี่ \x1b[2J\u{9b}\n\u{202e}\"it's\"";
    let reason = not_read(&answering(&[("error", reason.as_bytes())]));
    let expected = r#"Plugin: ไม่มีเวลาที่นี่ \u{1b}[2J\u{9b}\n\u{202e}"it's""#;
    assert_eq!(reason, expected);
}

#[test]
fn what_is_no_plugin_is_said() {
    let no_section = wasm("(module)");
    let opens_ours = wasm(&format!(
        "(module {})",
        section(&ABOUT.replace("lrc", "kar"))
    ));
    let other = wasm(&format!(
        "(module {})",
        section(&ABOUT.replace(r#""api": 1"#, r#""api": 2"#))
    ));
    let no_call = wasm(&text_with(&[MEMORY, SPACE]));
    for (plugin, reason) in [
        (&b"la"[..], "it is not WebAssembly, or its end is missing"),
        (&no_section, "it has no section with the name qaraoke"),
        (
            &opens_ours,
            "it opens .kar files, which Qaraoke reads itself",
        ),
        (&other, "it is made for API 2"),
        (&no_call, "qaraoke_read is missing, or of another kind"),
    ] {
        let expected = Err(format!("This is no plugin: {reason}"));
        assert_eq!(try_plugin(plugin), expected);
    }
}

#[test]
fn a_file_with_another_ending_is_not_for_the_plugin() {
    let about = ABOUT.replace("lrc", "abc");
    let text = [&section(&about), MEMORY, SPACE, &read_call("unreachable")].join("\n");
    let result = try_plugin(&wasm(&format!("(module {text})")));
    let expected = Err("this plugin opens abc, and not this file".to_owned());
    assert_eq!(result, expected);
}
