//! The folders in the settings, and what the last rows say about the app.

use gpui::{ClipboardItem, ClipboardKind};

use super::*;
use crate::system;

const QUESTION: &str = "เอา songs ออกไหม ไฟล์เพลงยังอยู่";

impl Party {
    /// The row of the folder with the songs.
    fn folder_row(&self) -> String {
        self.folder.songs().display().to_string()
    }

    /// What the first row of this text says at its end.
    pub(super) fn end_of(&mut self, text: &str) -> Option<String> {
        let page = self.settings().unwrap();
        let place = self.rows().iter().position(|row| row == text)?;
        let ends = self.cx.read(|cx| page.read(cx).ends_of_rows(cx));
        ends.into_iter().nth(place).map(|[_, end]| end)
    }

    fn choose_folder(&mut self, folder: PathBuf) {
        self.cx.platform().simulate_path_prompt_response(|options| {
            assert!(options.directories && options.multiple && !options.files);
            Some(vec![folder])
        });
    }

    /// Adds a folder with one song from the settings.
    fn add_another(&mut self, title: &str) -> PathBuf {
        let folder = self.folder.0.join(title);
        fs::create_dir_all(&folder).unwrap();
        write_song(&folder, title, "", 60_000, &["la"]);
        self.select_setting(words::ADD_FOLDER.thai);
        self.press("enter");
        self.choose_folder(folder.clone());
        let row = folder.display().to_string();
        self.wait_until(|party| party.end_of(&row).as_deref() == Some("1 เพลง"));
        folder
    }

    /// Answers the question about the folder with the songs.
    fn take_out(&mut self) {
        let row = self.folder_row();
        self.select_setting(&row);
        self.press("enter enter");
        assert!(!self.rows().contains(&row));
        self.wait_until(|party| party.find("Moon").is_empty());
        self.press("escape");
    }

    pub(super) fn copy(&mut self, text: &str) {
        let item = ClipboardItem::new_string(text.to_owned());
        self.cx
            .update(|_, cx| cx.write_clipboard(ClipboardKind::Standard, item));
    }

    pub(super) fn copied(&mut self) -> Option<String> {
        let read = |_: &mut Window, cx: &mut App| cx.read_clipboard(ClipboardKind::Standard);
        self.cx.update(read).and_then(|item| item.text())
    }

    fn find(&mut self, text: &str) -> Vec<String> {
        let window = self.window.clone();
        let songs = self
            .cx
            .read(|cx| window.read(cx).host.read(cx).search(text));
        songs.iter().map(|song| song.title.clone()).collect()
    }
}

#[test]
fn a_folder_is_taken_out_after_one_question_and_its_files_stay() {
    let mut party = Party::new(two_songs());
    let row = party.folder_row();
    party.select_setting(&row);
    assert_eq!(party.rows()[0], row, "the folders come first");
    assert_eq!(party.end_of(&row).as_deref(), Some("2 เพลง"));

    // However long the key is held down, somebody has to press it again.
    party.hold_down("enter");
    assert_eq!(party.selected_setting().as_deref(), Some(QUESTION));
    // Another row and a closed page mean no.
    party.press("down up");
    assert_eq!(party.selected_setting().as_deref(), Some(&*row));
    party.press("enter escape");
    party.select_setting(&row);
    assert_eq!(party.find("").len(), 2);

    party.press("enter enter");
    let first = party.rows().into_iter().next();
    assert_eq!(first.as_deref(), Some(words::ADD_FOLDER.thai));
    party.wait_until(|party| party.find("").is_empty());
    party.press("escape");
    assert_eq!(party.empty_list_text(), Some(words::NO_SONGS));
    for name in ["Moon.kar", "Sun.kar"] {
        assert!(party.folder.songs().join(name).is_file());
    }
}

#[test]
fn a_question_is_not_answered_on_the_row_of_another_folder() {
    let mut party = Party::new(two_songs());
    party.add_another("Star");
    let row = party.folder_row();
    party.select_setting(&row);
    party.press("enter enter");
    // The next folder has moved up to the same place.
    let star = party.folder.0.join("Star").display().to_string();
    assert_eq!(party.selected_setting(), Some(star));
    party.press("enter");
    let question = words::remove_folder_question("Star").thai;
    assert_eq!(party.selected_setting(), Some(question));
    party.wait_until(|party| party.find("") == ["Star"]);
}

#[test]
fn the_songs_of_a_folder_leave_the_queue_and_the_one_on_the_stage_is_sung_to_its_end() {
    let folder = Folder::new();
    folder.add_song("Moon", "", 3000);
    folder.add_song("Sun", "", 3000);
    let mut party = Party::new(folder);
    party.add_another("Star");
    party.press("escape");
    party.sing("Moon");
    party.press("up up");
    party.press("escape");
    party.add_to_queue(&["Sun", "Star", "Moon"]);
    assert_eq!(party.queue(), ["Sun", "Star", "Moon"]);

    party.take_out();
    assert_eq!(party.queue(), ["Star"]);
    assert_eq!(party.song_on().as_deref(), Some("Moon"));
    party.play(ms(2000));
    assert_eq!(party.song_on().as_deref(), Some("Moon"));
    party.wait_until(|party| {
        party.play(ms(500));
        party.song_on().as_deref() == Some("Star")
    });

    // What was set for the song is there again with its folder.
    party.add_folder();
    party.sing("Moon");
    assert_eq!(party.song_settings().map(|song| song.key), Some(2));
}

#[test]
fn a_song_that_is_opening_does_not_come_when_its_folder_goes() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.press("escape");
    party.add_to_queue(&["Sun"]);
    party.open_next();
    let (window, songs) = (party.window.clone(), party.folder.songs());
    party.cx.update(|_, cx| {
        let host = window.read(cx).host.clone();
        assert!(host.read(cx).opening_title().is_some());
        host.update(cx, |host, cx| host.remove_folder(&songs, cx));
    });
    party.play(ms(12_000));
    assert_eq!(party.song_on(), None);
    assert!(party.queue().is_empty() && !party.is_on_stage());
}

#[test]
fn a_folder_that_is_away_says_so_and_keeps_its_songs() {
    let mut party = Party::new(two_songs());
    let (row, songs) = (party.folder_row(), party.folder.songs());
    let away = party.folder.0.join("away");
    party.select_setting(&row);
    fs::rename(&songs, &away).unwrap();
    party.wait_until(|party| party.end_of(&row).as_deref() == Some("เข้าไม่ถึง 2 เพลง"));
    assert_eq!(party.find("").len(), 2);
    fs::rename(&away, &songs).unwrap();
    party.wait_until(|party| party.end_of(&row).as_deref() == Some("2 เพลง"));
}

#[test]
fn looking_again_finds_what_is_new_changed_and_gone() {
    let mut party = Party::new(two_songs());
    party.select_setting(words::LOOK_AGAIN.thai);
    party.press("enter");
    let nothing = Some(words::NO_NEW_SONGS.thai);
    party.wait_until(|party| party.selected_setting().as_deref() == nothing);
    party.press("down up");
    let look = Some(words::LOOK_AGAIN.thai);
    assert_eq!(party.selected_setting().as_deref(), look);

    party.folder.add_song("Star", "", 2000);
    party.folder.add_song("Moon", "Somsak", 9000);
    fs::remove_file(party.folder.songs().join("Sun.kar")).unwrap();
    party.press("enter");
    party.wait_until(|party| party.selected_setting().as_deref() == Some("เพิ่มแล้ว 1 เพลง"));
    assert_eq!(party.find(""), ["Moon", "Star"]);
    assert_eq!(party.find("Somsak"), ["Moon"]);
}

#[test]
fn the_row_that_looks_again_says_how_far_it_is() {
    let folder = Folder::new();
    // Enough of them that a scan is seen on its way.
    for number in 0..300 {
        folder.add_song(&format!("Song {number}"), "", 1000);
    }
    let mut party = Party::new(folder);
    party.select_setting(words::LOOK_AGAIN.thai);
    party.press("enter");
    let nothing = Some(words::NO_NEW_SONGS.thai);
    party.wait_until(|party| {
        if party.selected_setting().as_deref() == nothing {
            party.press("enter");
        }
        // A scan of files that did not change is often over within one pause of this wait, so it looks many times.
        (0..100).any(|_| {
            party.cx.advance_clock(ms(100));
            let row = party.selected_setting();
            row.is_some_and(|row| row.starts_with("กำลังหาเพลง พบแล้ว "))
        })
    });
    party.wait_until(|party| party.selected_setting().as_deref() == nothing);
}

#[test]
fn one_key_copies_the_version_and_the_system() {
    let mut party = Party::new(two_songs());
    let version = words::version(system::VERSION).thai;
    let about = format!("Qaraoke {}, {}", system::VERSION, system::name());
    for row in [version, system::name()] {
        party.copy("");
        party.select_setting(&row);
        assert_eq!(party.end_of(&row).as_deref(), Some(words::COPY.thai));
        party.press("enter");
        let copied = party.copied();
        assert_eq!(copied.as_deref(), Some(&*about));
        assert_eq!(party.end_of(&row).as_deref(), Some(words::COPIED.thai));
        party.press("up");
        assert_eq!(party.end_of(&row).as_deref(), Some(words::COPY.thai));
    }
}

#[test]
fn the_licenses_are_the_last_row_and_open_from_there() {
    let mut party = Party::new(two_songs());
    party.select_setting(words::LICENSES.thai);
    assert_eq!(
        party.rows().last().map(String::as_str),
        Some(words::LICENSES.thai)
    );
    party.press("enter");
    let opened = party.cx.platform().opened_path();
    assert_eq!(opened, Some(party.folder.licenses()));
}
