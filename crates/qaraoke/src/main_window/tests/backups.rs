//! One file with everything: saved, asked about, and put together with what another computer has.

use super::{
    new_year::{eve, room_at},
    summary::short_songs,
    taps::with_music,
    *,
};
use crate::{backups::Failure, tap_page::Step, theme::Theme, words::Text};

const SAVE: Text = words::SAVE_BACKUP;
const BRING: Text = words::BRING_BACK;

impl Party {
    fn file(&self) -> PathBuf {
        self.folder.0.join("backup.json")
    }

    /// Saves to this place, or to none, and gives what the row says then.
    fn save_backup(&mut self, file: Option<PathBuf>) -> String {
        self.select_setting(SAVE.thai);
        self.press("enter");
        self.put_picture(file);
        self.settled(words::SAVING.thai)
    }

    /// Chooses a file, and gives what the row asks or says then.
    fn choose_backup(&mut self, file: Option<PathBuf>) -> String {
        self.select_setting(BRING.thai);
        self.press("enter");
        let platform = self.cx.platform();
        platform.simulate_path_prompt_response(|options| {
            assert!(options.files && !options.directories && !options.multiple);
            file.map(|file| vec![file])
        });
        self.settled(words::OPENING.thai)
    }

    /// The selected row, when it no longer says that it is busy.
    fn settled(&mut self, busy: &str) -> String {
        self.wait_until(|party| party.selected_setting().is_some_and(|row| row != busy));
        self.selected_setting().unwrap()
    }

    /// Whether one of the rows has this at its end.
    fn ends_with_status(&mut self, status: &str) -> bool {
        let page = self.settings().unwrap();
        let ends = self.cx.read(|cx| page.read(cx).ends_of_rows(cx));
        ends.iter().any(|[_, end]| end == status)
    }

    fn backup_hint(&mut self) -> Option<String> {
        let page = self.settings().unwrap();
        self.cx.read(|cx| page.read(cx).about_selected(cx))
    }

    fn host(&mut self) -> Entity<Host> {
        let window = self.window.clone();
        self.cx.read(|cx| window.read(cx).host.clone())
    }

    fn songs_sung(&mut self) -> usize {
        let host = self.window.clone();
        self.cx.read(|cx| {
            let night = host.read(cx).host.read(cx).night();
            night.map_or(0, |night| night.songs())
        })
    }
}

fn said(failure: Failure) -> Option<String> {
    Some(words::no_backup(failure).thai.to_owned())
}

/// A computer where Moon was sung, with another theme, and its backup.
fn with_backup() -> (Party, PathBuf) {
    let mut party = Party::new(short_songs());
    party.sing_through("Moon");
    party.select_setting("กลางคืน");
    party.press("right");
    let file = party.file();
    let saved = party.save_backup(Some(file.with_extension("")));
    assert_eq!(saved, "เพลงโปรด 0 ร้อง 1 ครั้ง ชื่อคน 0");
    assert!(party.ends_with_status(words::SAVED.thai));
    assert_eq!(party.backup_hint(), None);
    assert_eq!(party.settings_said(), None);
    (party, file)
}

#[test]
fn a_file_of_one_computer_is_put_in_on_another_after_a_question() {
    let (from, file) = with_backup();
    let text = fs::read_to_string(&file).unwrap();
    let start: String = text.lines().take(12).collect();
    assert!(start.contains("ชื่อของคนที่ร้อง") && start.contains("names of people"));

    let mut party = Party::new(short_songs());
    assert_eq!((party.songs_sung(), party.theme()), (0, Theme::Night));
    let question = party.choose_backup(Some(file.clone()));
    assert_eq!(question, "ใส่ไหม เพลงโปรด 0 ร้อง 1 ครั้ง ชื่อคน 0");
    // Another row means no.
    party.press("up down");
    assert_eq!(party.selected_setting().as_deref(), Some(BRING.thai));
    assert_eq!(party.songs_sung(), 0);

    party.choose_backup(Some(file));
    party.press("enter");
    party.wait_until(|party| party.selected_setting().as_deref() == Some(words::BROUGHT_BACK.thai));
    assert_eq!(party.songs_sung(), 1);
    assert_eq!(party.theme(), from_theme(from));
    party.press("escape");
    party.sing_through("Sun");
    assert_eq!(party.songs_sung(), 2);
}

fn from_theme(mut party: Party) -> Theme {
    let theme = party.theme();
    assert_ne!(theme, Theme::Night);
    theme
}

#[test]
fn nobody_brings_anything_back_while_somebody_sings() {
    let (mut party, file) = with_backup();
    party.press("escape");
    party.sing("Rest");
    party.select_setting(BRING.thai);
    party.press("enter");
    assert_eq!(party.settings_said(), said(Failure::Singing));
    // Also not when the song began after the question.
    let backup = qaraoke_library::Backup::open(&file, |_| true).unwrap();
    let host = party.host();
    let begins = party
        .cx
        .update(|_, cx| host.update(cx, |host, cx| host.bring_back(backup, cx)));
    assert!(!begins && party.has_library());
    // Saving is fine.
    fs::remove_file(&file).unwrap();
    party.save_backup(Some(file.clone()));
    assert!(file.exists());
}

#[test]
fn a_file_that_is_no_good_changes_nothing_and_the_page_says_why() {
    let (mut party, file) = with_backup();
    let broken = party.folder.sound_font();
    let newer = party.folder.0.join("newer.json");
    fs::write(&newer, r#"{"format": 2}"#).unwrap();
    let huge = party.folder.0.join("huge.json");
    fs::File::create(&huge)
        .unwrap()
        .set_len(100_000_001)
        .unwrap();
    let none = party.folder.0.join("none.json");
    for (file, failure) in [
        (broken, Failure::Broken),
        (newer, Failure::Newer),
        (huge, Failure::TooLarge),
        (none, Failure::Unreadable),
    ] {
        assert_eq!(party.choose_backup(Some(file)), BRING.thai);
        assert_eq!(party.settings_said(), said(failure));
        party.press("up");
        assert_eq!(party.settings_said(), None);
    }
    assert_eq!(party.choose_backup(None), BRING.thai);
    assert_eq!(party.settings_said(), None);
    assert_eq!(party.songs_sung(), 1);

    // A place that cannot be written, and one that nobody chose.
    let before = fs::read(&file).unwrap();
    let place = party.folder.0.join("none").join("backup.json");
    assert_eq!(party.save_backup(Some(place)), SAVE.thai);
    assert_eq!(party.settings_said(), said(Failure::NotWritten));
    assert_eq!(party.save_backup(None), SAVE.thai);
    assert_eq!(party.settings_said(), None);
    assert_eq!(fs::read(&file).unwrap(), before);
}

#[test]
fn a_song_that_cannot_be_put_in_leaves_all_as_it_was() {
    let (mut party, _) = with_backup();
    // A song made elsewhere, for a place that is a file here.
    let file = party.folder.0.join("made.json");
    let sum = "4f8b42c22dd3729b519ba6f68d2da7cc5b2d606d05daed5ad5128cc03e6c6358";
    let text = format!(
        r#"{{"format": 1, "settings": {{}}, "names": {{}}, "history": [], "songs": [{{"song": "digest:{sum}",
        "favourite": true, "settings": null, "made_here": {{"name": "x", "base64": "YWJj"}}}}]}}"#
    );
    fs::write(&file, text).unwrap();
    let question = party.choose_backup(Some(file));
    assert_eq!(question, "ใส่ไหม เพลงโปรด 1 ร้อง 0 ครั้ง ชื่อคน 0");
    let made = "มีเพลงที่ทำเอง 1 เพลงอยู่ในไฟล์ด้วย";
    assert_eq!(party.backup_hint().as_deref(), Some(made));
    party.press("enter");
    party.wait_until(|party| party.settings_said().is_some());
    assert_eq!(party.settings_said(), said(Failure::Broken));
    assert_eq!(party.songs_sung(), 1);
}

#[test]
fn a_key_that_comes_twice_asks_for_one_file() {
    let (mut party, file) = with_backup();
    fs::remove_file(&file).unwrap();
    // The row still says what was saved.
    party.press("down");
    party.select_setting(SAVE.thai);
    party.press("enter enter down enter");
    assert!(party.rows().contains(&words::SAVING.thai.to_owned()));
    assert_eq!(party.settings_said(), None);
    party.put_picture(Some(file.clone()));
    assert!(!party.cx.platform().did_prompt_for_new_path());
    party.wait_until(|party| party.ends_with_status(words::SAVED.thai));
    assert!(file.exists());

    // While a file is chosen, neither row does anything more.
    party.select_setting(BRING.thai);
    party.press("enter enter");
    assert_eq!(
        party.selected_setting().as_deref(),
        Some(words::OPENING.thai)
    );
    party.press("up enter down");
    assert!(!party.cx.platform().did_prompt_for_new_path());
    party
        .cx
        .platform()
        .simulate_path_prompt_response(|_| Some(vec![file]));
    party.wait_until(|party| {
        let row = party.selected_setting();
        row.is_some_and(|row| row.starts_with("ใส่ไหม"))
    });
}

#[test]
fn what_belongs_to_this_computer_is_not_in_the_file_and_the_page_names_what_helps_nobody() {
    let folder = short_songs();
    let sound_font = folder.sound_font();
    let mut party = Party::start(folder, Some(sound_font), room_at(eve("22:00:00")));
    let host = party.host();
    let today = party.cx.read(|cx| host.read(cx).today());
    assert_eq!(today.to_string(), "2026-12-31");
    party.cx.update(|_, cx| {
        host.update(cx, |host, cx| {
            host.set_setting("speaker", "Living room");
            host.set_setting("theme", "sea");
            host.toggle_favourite(Path::new("/away.kar"), cx);
        });
    });
    let file = party.file();
    party.save_backup(Some(file.clone()));
    let left_out = words::left_out(&qaraoke_library::BackupContents {
        unknown: 1,
        ..Default::default()
    });
    assert_eq!(party.settings_said(), left_out.map(|text| text.thai));
    let text = fs::read_to_string(file).unwrap();
    assert!(text.contains("sea") && !text.contains("Living room"));
}

#[test]
fn the_row_says_when_a_file_is_being_put_in() {
    let (mut party, file) = with_backup();
    party.choose_backup(Some(file));
    let page = party.settings().unwrap();
    let text = party.cx.update(|_, cx| {
        let backups = page.read(cx).backups();
        backups.update(cx, |backups, cx| {
            backups.bring_back(cx);
            backups.bring_back_text().0
        })
    });
    assert_eq!(text, words::PUTTING_IN.into());
    party.settled(words::PUTTING_IN.thai);
    assert_eq!(
        party.selected_setting().as_deref(),
        Some(words::BROUGHT_BACK.thai)
    );
}

#[test]
fn songs_that_were_made_here_are_named_after_saving() {
    let (mut party, file) = with_backup();
    let (host, moon) = (party.host(), party.folder.songs().join("Moon.kar"));
    party.cx.read(|cx| {
        let host = host.read(cx);
        host.library().unwrap().mark_made_here(&moon);
    });
    party.press("down");
    party.save_backup(Some(file));
    let made = "มีเพลงที่ทำเอง 1 เพลงอยู่ในไฟล์ด้วย";
    assert_eq!(party.backup_hint().as_deref(), Some(made));
}

#[test]
fn songs_in_the_queue_stay_the_ones_that_phones_know() {
    let (mut party, file) = with_backup();
    party.choose_backup(Some(file));
    let (host, moon) = (party.host(), party.folder.songs().join("Moon.kar"));
    let sun = party.folder.songs().join("Sun.kar");
    // The first one goes, so the second is not where its id would put it after a start.
    party.cx.update(|_, cx| {
        host.update(cx, |host, _| {
            let library = host.library_mut().unwrap();
            library.edit_queue(|queue| {
                queue.add(&moon);
                queue.add(&sun);
                queue.remove(queue.entries()[0].id);
            });
        });
    });
    let waiting = |party: &mut Party| {
        let entries = party.cx.read(|cx| host.read(cx).waiting().to_vec());
        let entries = entries.into_iter().map(|entry| (entry.id, entry.path));
        entries.collect::<Vec<_>>()
    };
    let before = waiting(&mut party);
    assert_eq!((before.len(), &before[0].1), (1, &sun));

    let backup = qaraoke_library::Backup::open(&party.file(), |_| true).unwrap();
    let meanwhile = party.cx.update(|_, cx| {
        host.update(cx, |host, cx| {
            assert!(host.bring_back(backup, cx) && !host.has_library());
            host.waiting()[0].id
        })
    });
    assert_eq!(meanwhile, before[0].0);
    party.wait_until(Party::has_library);
    assert_eq!(waiting(&mut party), before);
}

/// The library is closed for a moment then, and the page for words stays open under the settings.
#[test]
fn work_on_words_goes_on_while_a_backup_goes_in() {
    let (_from, file) = with_backup();
    let mut party = Party::new(with_music(60_000));
    party.open_words();
    let before = party.pieces();
    let backup = qaraoke_library::Backup::open(&file, |_| true).unwrap();
    let host = party.host();
    let kept = party
        .cx
        .read(|cx| host.read(cx).setting("tapped").map(str::to_owned));
    assert!(kept.is_some());
    party.cx.update(|_, cx| {
        let begins = host.update(cx, |host, cx| host.bring_back(backup, cx));
        assert!(begins && !host.read(cx).has_library());
        // A file that is opened now still finds its words.
        assert_eq!(host.read(cx).setting("tapped"), kept.as_deref());
    });
    // Nothing ran since then, so the library is still closed.
    party.taps(|page, cx| {
        assert!(!host.read(cx).has_library());
        page.press_space(cx);
    });
    let after = party.pieces();
    assert_ne!(after, before);
    party.wait_until(Party::has_library);
    assert_eq!(party.songs_sung(), 1);
    drop_party(party, |folder| {
        let mut party = Party::start(folder, None, Arc::default());
        party.open_taps();
        party.wait_until(|party| party.step() == Some(Step::Words));
        assert_eq!(party.pieces(), after);
    });
}
