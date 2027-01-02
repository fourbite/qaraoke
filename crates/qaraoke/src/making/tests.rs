//! What is wrong with a package, in words, and the check and the file of one.

use std::{
    fs,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use qaraoke_plugins::{
    Package, Unfit, hash_of,
    script::{Clock, Miss, Song},
    words::{LOOK, MANIFEST},
};
use qaraoke_song::Music;
use serde_json::{Value, json};

use super::*;
use crate::plugins::tests::{COLORS, colors_json, png};

struct Folder(PathBuf);

impl Folder {
    fn new(files: &[(&str, &[u8])]) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("qaraoke-making-{}-{number}", std::process::id());
        let folder = Self(std::env::temp_dir().join(name));
        fs::create_dir_all(folder.made()).unwrap();
        for (name, content) in files {
            folder.save(name, content);
        }
        folder
    }

    /// With a script on the stage.
    fn with_script(script: &str) -> Self {
        let manifest = manifest(&json!({}));
        Self::new(&[
            ("plugin.json", manifest.as_bytes()),
            ("script.js", script.as_bytes()),
        ])
    }

    fn made(&self) -> PathBuf {
        self.0.join("made")
    }

    fn save(&self, name: &str, content: &[u8]) {
        fs::write(self.made().join(name), content).unwrap();
    }

    fn check(&self) -> Result<String, String> {
        check::check_with(&short_song(), &self.made(), &patient(), Language::English)
    }

    /// Why it is not taken.
    fn refused(&self) -> Found {
        let Err(refusal) = Made::read(&self.made()) else {
            panic!("it is taken");
        };
        Found::in_package(&refusal, &self.made())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Ten seconds of beats, without words.
fn short_song() -> Song {
    let song = crate::demo::song();
    let track = [
        &[0, 0x90, 60, 100][..],
        &[0xCE, 0x10, 0x80, 60, 0],
        &[0, 0xFF, 0x2F, 0],
    ]
    .concat();
    let head = b"MThd\0\0\0\x06\0\0\0\x01\x01\xF4MTrk";
    let file = [&head[..], &(track.len() as u32).to_be_bytes(), &track].concat();
    Song {
        title: song.title,
        lyrics: Vec::new(),
        music: Music::from_midi(&file).unwrap(),
    }
}

/// Nothing is ever late.
fn patient() -> Clock {
    let start = Instant::now();
    Clock {
        wall: Arc::new(move || start),
        worked: Arc::new(|| Duration::ZERO),
    }
}

fn manifest(more: &Value) -> String {
    let mut manifest = json!({
        "api": 1, "id": "made", "name": "Mine", "about": "Draws", "version": "1", "by": "Me",
        "license": "CC0-1.0", "script": "script.js", "place": "stage",
    });
    for (field, value) in more.as_object().unwrap() {
        manifest[field] = value.clone();
    }
    serde_json::to_string_pretty(&manifest).unwrap()
}

fn plugins() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins")
}

#[test]
fn every_field_that_is_wrong_has_its_line_and_its_help() {
    for field in MANIFEST
        .iter()
        .filter(|field| !matches!(field.name, "look" | "script" | "page"))
    {
        let text = manifest(&json!({field.name: {"no": 1}}));
        let folder = Folder::new(&[("plugin.json", text.as_bytes()), ("script.js", b"")]);
        let found = folder.refused();
        let name = field.name;
        let quoted = format!("\"{name}\"");
        let line = text
            .lines()
            .position(|line| line.contains(&quoted))
            .unwrap()
            + 1;
        let place = found.place.unwrap().english;
        assert_eq!(place, format!("plugin.json, line {line}"), "{name}");
        assert_eq!(
            found.what.english,
            format!("{name} is missing, or cannot be what it is")
        );
        assert!(found.what.thai.starts_with(name));
        assert!(found.help.is_some(), "{name}");
    }
}

#[test]
fn every_part_of_a_look_that_is_wrong_has_its_line() {
    let manifest = manifest(&json!({"look": "look.json"}));
    let refused = |look: &Value| {
        let look = serde_json::to_string_pretty(look).unwrap();
        let folder = Folder::new(&[
            ("plugin.json", manifest.as_bytes()),
            ("script.js", b""),
            ("look.json", look.as_bytes()),
            ("a.txt", b"only text"),
        ]);
        (folder.refused(), look)
    };
    for field in LOOK {
        let (found, look) = refused(&json!({"a": 1, field.name: 7}));
        let quoted = format!("\"{}\"", field.name);
        let line = look
            .lines()
            .position(|line| line.contains(&quoted))
            .unwrap()
            + 1;
        assert_eq!(
            found.place.unwrap().english,
            format!("look.json, line {line}")
        );
        assert!(found.help.is_some(), "{}", field.name);
    }
    for (look, line) in [
        (json!({"typeface": "a.txt"}), 2),
        (json!({"background": "a.txt"}), 2),
        (json!({"sounds": {"end": "a.txt"}}), 3),
        (json!({"words": {"enter": "a"}}), 3),
        (json!({"typeface": "b.ttf"}), 2),
    ] {
        let (found, _) = refused(&look);
        let place = found.place.unwrap().english;
        assert_eq!(place, format!("look.json, line {line}"), "{look}");
    }
    let mut close = COLORS;
    close[3] = "#606060";
    let (found, _) = refused(&json!({"colors": colors_json(close)}));
    assert!(found.place.unwrap().english.starts_with("look.json, line "));
    assert!(found.help.unwrap().english.contains("brighter or darker"));
}

#[test]
fn what_is_about_the_whole_folder_says_so() {
    let found = Folder::new(&[]).refused();
    assert!(found.what.english.contains("There is no plugin.json in it"));
    assert_eq!(found.place, None);
    assert!(found.help.unwrap().english.contains("start-here"));
    let folder = Folder::with_script("");
    folder.save("a.png", b"no picture");
    let found = folder.refused();
    assert_eq!(found.place.unwrap().english, "a.png");
    folder.save("plugin.json", b"{\"api\": 1,}");
    let found = folder.refused();
    assert!(
        found
            .what
            .english
            .starts_with("This file is no JSON that can be read: ")
    );
    assert!(found.help.unwrap().english.contains("there is no comma"));
}

/// Each way in which an answer is not taken, and something that only its help says.
#[test]
fn every_mistake_of_a_script_has_its_own_help() {
    let shape = |shape: &str| {
        format!("function hear() {{ return {{ parts: [{{ name: 'a', shapes: [{shape}] }}] }}; }}")
    };
    let answers = |answer: &str| format!("function hear() {{ return {answer}; }}");
    let deep = "{ group: [".repeat(5) + &"] }".repeat(5);
    let all = [
        ("function her() {}".to_owned(), "function hear(event)"),
        ("async function hear() {}".to_owned(), "async away"),
        ("function hear( {".to_owned(), "bracket"),
        (
            "function hear() { setTimeout(hear); }".to_owned(),
            "spelled right",
        ),
        ("function hear() { hear(); }".to_owned(), "calls itself"),
        (
            answers("{ a: 'a'.repeat(300000) }"),
            "only words that the app knows",
        ),
        (shape("{ circle: [1, 1, 1], color: 'red' }"), "six digits"),
        (shape("{ circle: [1, 1] }"), "a circle 3"),
        (shape("{ circle: [1, 1, 1], alpha: 'a' }"), "divided by 0"),
        (
            shape("{ path: [[0, 0], [9, 9], [9, 0], [0, 9]] }"),
            "once around",
        ),
        (shape("{ path: [[0, 0]] }"), "3 to 100 points"),
        (
            answers("{ parts: [{ name: 'a' }] }"),
            "in the answer to start",
        ),
        (
            answers("{ parts: [{ name: 'a', shapes: [] }, { name: 'a', shapes: [] }] }"),
            "name of its own",
        ),
        (shape("{}"), "only one"),
        (
            shape("...Array(501).fill({ circle: [1, 1, 1] })"),
            "Draw less",
        ),
        (
            shape("{ image: 'a.png', at: [0, 0, 1, 1] }"),
            "letter by letter",
        ),
        (shape("{ text: 'a' }"), "at: [x, y]"),
        (shape("{ text: 7, at: [0, 0] }"), "on one line"),
        (shape(&deep), "four deep"),
        (
            shape("{ circle: [1, 1, 1], move: { again: 3 } }"),
            "there and back",
        ),
        (answers("{ parts: 1 }"), "in [ ]"),
        (answers("{ lyrics: 1 }"), "in { }"),
        (answers("{ do: Array(9).fill({ next: true }) }"), "up to 8"),
        (answers("{ do: [{ sing: 1 }] }"), "one of these names"),
        (answers("{ do: [{ sound: 'a.wav' }] }"), "ends in .wav"),
        (answers("{ do: [{ move: 1 }] }"), "to: 0"),
        (answers("{ do: [{ next: false }] }"), "leave it out"),
        (answers("{ do: [{ pause: 1 }] }"), "quotation marks"),
        (answers("{ do: [{ add: -1 }] }"), "song from found"),
        (answers("{ keys: ['F9'] }"), "up to F8"),
        (answers("{ remember: 'a'.repeat(70000) }"), "another day"),
        (
            "function hear() { throw new Error('oh'); }".to_owned(),
            "added last",
        ),
    ];
    let mut helps = Vec::new();
    for (script, words) in all {
        let said = Folder::with_script(&script).check().unwrap_err();
        assert!(said.contains(words), "{script}: {said}");
        assert!(said.contains("\n  script.js"), "{said}");
        helps.push(words);
    }
    helps.dedup();
    assert_eq!(helps.len(), 32);
    for miss in [Miss::Late, Miss::Stuck, Miss::TooMuchMemory, Miss::Broken] {
        let found = Found::in_script(&Mistake::new(miss), &script_in(Path::new("nowhere")));
        assert!(
            found
                .what
                .english
                .starts_with("The script does not fit: it ")
        );
        assert_eq!(found.place.unwrap().english, "script");
        assert!(found.help.is_some());
    }
}

#[test]
fn a_mistake_reads_well_in_both_languages() {
    let mistake = Mistake {
        miss: Miss::Wrong("a color is not like #1a2b3c".into()),
        shape: Some(("shapes[3]".into(), "lamps".into())),
        lines: vec![4, 9],
    };
    let folder = Folder::with_script("");
    let found = Found::in_script(&mistake, &script_in(&folder.made()));
    let english = "a color is not like #1a2b3c
  script.js, line 4 or 9, shapes[3] of the part “lamps”
  Write a colour as # and six digits, such as \"#ffb224\". For see-through there is alpha";
    assert_eq!(found.lines(Language::English), english);
    let thai = found.lines(Language::Thai);
    assert!(
        thai.contains("script.js บรรทัด 4 หรือ 9, shapes[3] ของ part “lamps”"),
        "{thai}"
    );
}

#[test]
fn what_we_made_passes_the_check() {
    // CI does the same with the whole song, in `.github/run_stage_page.py`.
    for name in ["start-here", "temple-fair"] {
        let said = check::check_with(
            &short_song(),
            &plugins().join(name),
            &patient(),
            Language::English,
        );
        let said = said.unwrap_or_else(|said| panic!("{name}:\n{said}"));
        assert!(said.ends_with("All of it fits"), "{said}");
        // Nothing in it is unknown.
        assert!(!said.contains("Note:"), "{said}");
    }
}

#[test]
fn the_check_says_how_far_each_limit_is() {
    let folder = Folder::with_script(
        "function hear() { return { part: 1, parts: [{ name: 'a', shapes: [{ rect: [0, 0, 90, 100], color: '#000000' }, { image: 'a.png', at: [0, 0, 9, 9] }] }] }; }",
    );
    folder.save("a.png", &png([0; 3]));
    let said = folder.check().unwrap();
    assert!(said.starts_with("Mine 1, Me\n"), "{said}");
    let row = |what: &str| {
        let row = said.lines().find(|row| row.ends_with(what));
        let row = row.unwrap_or_else(|| panic!("{what}: {said}"));
        row.split_whitespace().take(4).collect::<Vec<_>>().join(" ")
    };
    assert_eq!(row("files in the package"), "3 / 200 2%");
    assert_eq!(row("images for the script"), "1 / 32 3%");
    let pixels = |said: &str| {
        let row = said
            .lines()
            .find(|row| row.ends_with("million pixels of all images"))
            .unwrap();
        row.split_whitespace().take(4).collect::<Vec<_>>().join(" ")
    };
    let mut large = Vec::new();
    image::GrayImage::new(1500, 1000)
        .write_to(
            &mut std::io::Cursor::new(&mut large),
            image::ImageFormat::Png,
        )
        .unwrap();
    let with_large = Folder::with_script("function hear() {}");
    with_large.save("large.png", &large);
    assert_eq!(pixels(&with_large.check().unwrap()), "1.5 / 8 19%");
    assert_eq!(row("shapes in a picture"), "2 / 500 0%");
    assert_eq!(row(" parts"), "1 / 16 6%");
    assert_eq!(row("ms for the slowest answer to start"), "0 / 500 0%");
    assert_eq!(row("ms for the slowest other answer"), "0 / 50 0%");
    let note = "Note: Qaraoke does not know part, and leaves it out. Did you mean parts?";
    assert!(said.contains(note), "{said}");
    // All of them are there, each with words of its own.
    let mut rows: Vec<_> = said.lines().filter(|row| row.contains('%')).collect();
    assert_eq!(rows.len(), 15, "{said}");
    rows.sort_unstable();
    rows.dedup();
    assert_eq!(rows.len(), 15);
}

#[test]
fn a_number_has_a_point_only_where_it_says_something() {
    let numbers = [0., 0.25, 3., 9.5, 10., 12.4, 500.];
    let all = ["0", "0.2", "3", "9.5", "10", "12", "500"];
    assert_eq!(numbers.map(check::short), all);
}

#[test]
fn a_bright_place_behind_the_words_is_a_note() {
    let bright =
        "function hear() { return { lyrics: { y: 42, size: 0.8 }, parts: [{ name: 'a', shapes: [
        { rect: [0, 50, 500, 10], color: '#ffffff' }] }] }; }";
    let said = Folder::with_script(bright).check().unwrap();
    assert!(
        said.contains("% black there. From lyrics.y - 15 * size to lyrics.y + 39 * size"),
        "{said}"
    );
}

#[test]
fn the_check_fails_when_something_does_not_fit() {
    let covers =
        "function hear() { return { parts: [{ name: 'a', shapes: Array.from({ length: 11 },
        () => ({ rect: [0, 0, 500, 100], color: '#000000' })) }] }; }";
    let said = Folder::with_script(covers).check().unwrap_err();
    let row = said.lines().find(|row| row.starts_with('!')).unwrap();
    assert!(row.contains("times the screen is covered"), "{said}");
    assert!(said.ends_with("Not all of it fits"));
    let flashes =
        "function hear(event) { return { parts: [{ name: 'a', shapes: [{ rect: [0, 0, 500, 100],
        move: { alpha: 0, over: 120, again: 'back' } }] }] }; }";
    let said = Folder::with_script(flashes).check().unwrap_err();
    assert!(
        said.contains("It flashes. The app would hold the picture back at 0:00, "),
        "{said}"
    );
    assert!(said.contains(", …. Let what is large"), "{said}");
    let breaks = "function hear(event) { if (event.bar === 2) throw 'no'; }";
    let said = Folder::with_script(breaks).check().unwrap_err();
    assert!(said.contains("That was with beat at 0:0"), "{said}");
}

#[test]
fn the_file_lies_beside_the_folder_and_is_the_same_package() {
    let folder = Folder::with_script("function hear() {}");
    folder.save("README.md", b"for me");
    let said = pack(&folder.made(), Language::English).unwrap();
    let file = folder.0.join("made.qaraoke");
    assert!(said.contains("made.qaraoke"), "{said}");
    let content = Package::read_file(&file).unwrap();
    let package = Package::from_zip(&content).unwrap();
    assert_eq!(package, Package::from_folder(&folder.made()).unwrap());
    // The same again, in the place of the one before.
    pack(&folder.made(), Language::English).unwrap();
    assert_eq!(
        hash_of(&Package::read_file(&file).unwrap()),
        hash_of(&content)
    );
    assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 2);
    fs::remove_file(&file).unwrap();
    fs::create_dir(&file).unwrap();
    fs::write(file.join("a"), "a").unwrap();
    let said = pack(&folder.made(), Language::English).unwrap_err();
    assert_eq!(said, words::NOT_WRITTEN.english);
    folder.save("plugin.json", b"{}");
    let said = pack(&folder.made(), Language::English).unwrap_err();
    // Nothing that is missing has a line.
    assert!(
        said.starts_with("api is missing, or cannot be what it is\n  plugin.json\n"),
        "{said}"
    );
}

/// Git must not change them on Windows, or they would give another file there.
#[test]
fn the_folder_to_start_from_is_the_same_on_every_system() {
    for file in fs::read_dir(plugins().join("start-here")).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_none_or(|ending| ending != "png") {
            let text = fs::read(&path).unwrap();
            assert!(!text.contains(&b'\r'), "{}", path.display());
        }
    }
}

#[test]
fn a_path_reads_as_people_write_it() {
    for (path, usual) in [
        (r"\\?\C:\made", r"C:\made"),
        (r"\\?\UNC\server\share\made", r"\\server\share\made"),
        ("/home/me/made", "/home/me/made"),
    ] {
        assert_eq!(usual_path(path), usual);
    }
}

#[test]
fn what_is_left_has_its_words_too() {
    let text = |more| manifest(&more);
    for (more, line, help) in [
        (json!({"id": "My Stage"}), "\"id\"", "my-stage"),
        (json!({"api": 2}), "\"api\"", "\"api\": 1"),
    ] {
        let text = text(more);
        let folder = Folder::new(&[("plugin.json", text.as_bytes()), ("script.js", b"")]);
        let found = folder.refused();
        let line = text.lines().position(|one| one.contains(line)).unwrap() + 1;
        let place = found.place.unwrap().english;
        assert_eq!(place, format!("plugin.json, line {line}"));
        assert!(found.help.unwrap().english.contains(help), "{help}");
    }
    let wrong = Found::in_package(&Refusal::Package(Unfit::BadId), Path::new("nowhere"));
    assert_eq!(wrong.what.english, "id is missing, or cannot be what it is");
    // The script is not in the folder.
    let folder = Folder::new(&[("plugin.json", text(json!({})).as_bytes())]);
    let help = folder.refused().help.unwrap();
    assert!(help.english.starts_with("Put the file into the folder"));
    let found = Found::in_package(&Refusal::NotSaved, Path::new("nowhere"));
    assert!(found.what.english.contains("Cannot keep the plugin"));
    assert_eq!((found.place, found.help), (None, None));
}

#[test]
fn a_moment_of_the_song_names_what_happened() {
    use qaraoke_plugins::script::{What, words::Unknown};
    let end = What::End {
        points: None,
        number: 0,
    };
    let key = What::Key { key: String::new() };
    for (what, name) in [(end, "end"), (key, "key"), (What::Wake, "wake")] {
        let said = words::moment_of_mistake(Duration::from_secs(61), &what);
        assert_eq!(
            said.english,
            format!("That was with {name} at 1:01 of the song")
        );
    }
    let once = words::flashes(&[Duration::from_secs(61)]).english;
    assert!(once.contains("back at 1:01. Let"), "{once}");
    // All five are named, and a sixth one is only hinted at.
    let many = |count| words::flashes(&vec![Duration::from_secs(61); count]).english;
    assert!(many(5).contains("1:01, 1:01. Let"), "{}", many(5));
    assert!(many(6).contains("1:01, …. Let"), "{}", many(6));
    let dark = words::darkened(0.634).english;
    assert!(dark.contains("puts 63% black there"), "{dark}");
    let unknown = Unknown {
        word: "opacity".to_owned(),
        near: None,
    };
    let said = words::nobody_knows(&unknown).english;
    assert_eq!(
        said,
        "Note: Qaraoke does not know opacity, and leaves it out"
    );
}
