//! Somebody corrects the words of a song and saves it, with the keys and a speaker that plays to memory.

use qaraoke_song::Problem;

use super::{
    taps::{WORDS, music, with_music},
    *,
};
use crate::{host::OwnSong, tap_page::Step};

/// The times of [`Party::tap_all`].
pub(super) const TIMES: [u128; 5] = [1000, 2000, 3000, 4000, 5000];

impl Party {
    /// The page with every piece of [`WORDS`] in time, open where they are corrected.
    fn to_correct(folder: Folder) -> Self {
        let mut party = Self::with_words(folder, WORDS);
        party.tap_all();
        party.press(&command("enter"));
        assert_eq!(party.step(), Some(Step::Check));
        assert!(!party.is_music_on());
        party
    }

    /// The same page at the last step.
    fn to_save(folder: Folder) -> Self {
        let mut party = Self::to_correct(folder);
        party.press(&command("enter"));
        assert_eq!(party.step(), Some(Step::Save));
        party
    }

    pub(super) fn starts(&mut self) -> Vec<u128> {
        let times = self.tapped_times();
        times.into_iter().map(|(start, _)| start).collect()
    }

    fn selected_piece(&mut self) -> (usize, usize) {
        self.taps(|page, _| page.piece()).unwrap()
    }

    /// The line that shows, how much of it has the colour, and the marked part, in pieces.
    fn on_stage(&mut self) -> (usize, usize, Option<usize>) {
        self.taps(|page, cx| page.on_stage(cx)).unwrap()
    }

    fn form(&mut self) -> (String, String, PathBuf) {
        self.taps(|page, cx| page.form(cx)).unwrap().unwrap()
    }

    /// What is in the field that has the cursor.
    fn field(&mut self) -> Option<String> {
        self.taps(|page, cx| page.field().map(|field| field.read(cx).text().to_owned()))
            .unwrap()
    }

    /// Writes this in the place of what is in the field.
    fn write(&mut self, text: &str) {
        self.press(&command("a"));
        self.cx.simulate_input(text);
        assert_eq!(self.field().as_deref(), Some(text));
    }

    fn invitation(&mut self) -> String {
        self.taps(TapPage::texts).unwrap()[0].clone().unwrap()
    }

    pub(super) fn save_as(&mut self, title: &str) {
        self.write(title);
        self.press("enter");
        self.wait_until(|party| party.taps(|page, _| page.saved_song()).unwrap().is_some());
    }

    pub(super) fn has_kept(&mut self, name: &str) -> Option<String> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let host = window.read(cx).host.read(cx);
            host.setting(name).map(str::to_owned)
        })
    }
}

#[test]
fn a_piece_is_moved_and_heard_again() {
    let mut party = Party::to_correct(with_music(60_000));
    assert_eq!(party.starts(), TIMES);
    let keys = party.page_keys();
    assert_eq!((keys[0], keys.len()), (words::ENTER_KEY, 9));
    party.press("right shift-right");
    assert_eq!(party.starts(), [1000, 2050, 3000, 4000, 5000]);
    // From a second before it, also when the music plays already.
    assert!(party.is_music_on());
    assert_eq!(party.position(), ms(1050));
    party.play(ms(500));
    party.press("shift-left shift-left");
    assert_eq!(party.starts(), [1000, 1950, 3000, 4000, 5000]);
    assert_eq!(
        (party.position(), party.selected_piece()),
        (ms(950), (0, 1))
    );
    // One press is one step.
    party.hold("shift-right");
    assert_eq!(party.starts(), TIMES);
    party.press(&command("z"));
    assert_eq!(party.starts()[1], 1950);
    assert!(!party.is_music_on());

    // In the first line, there is no time before the start.
    party.press("up shift-left");
    assert_eq!((party.starts()[0], party.position()), (950, ms(0)));
}

#[test]
fn it_is_heard_from_the_line_that_was_chosen() {
    let mut party = Party::to_correct(with_music(60_000));
    assert_eq!(party.on_stage(), (0, 0, Some(0)));
    party.press("down enter");
    assert!(party.is_music_on());
    assert_eq!(party.position(), ms(1000));
    // The line before it is heard first, and is not the one that was asked for.
    party.play(ms(1500));
    assert_eq!(party.on_stage(), (1, 0, Some(0)));
    party.play(ms(1500));
    assert_eq!(party.on_stage(), (1, 1, Some(0)));
    party.play(ms(1000));
    assert_eq!(party.on_stage(), (1, 2, Some(0)));
    party.press("enter");
    assert!(!party.is_music_on());
    assert_eq!(party.selected_piece(), (1, 0), "it is still in that line");

    party.press("up enter");
    assert_eq!(party.position(), ms(0));
    party.play(ms(1100));
    assert_eq!(party.on_stage(), (0, 1, Some(0)));
    party.play(ms(4000));
    assert_eq!(party.on_stage(), (1, 2, None));
    // The key is for what is heard, and not for the line where it started.
    party.press("left");
    assert_eq!(
        (party.selected_piece(), party.is_music_on()),
        ((1, 0), false)
    );
    party.press("enter tab");
    party.play(ms(1000));
    assert_eq!(party.position(), ms(1500), "at half the speed");
}

#[test]
fn the_arrows_go_through_every_piece() {
    let mut party = Party::to_correct(with_music(60_000));
    let mut go = |keys: &str| {
        party.press(keys);
        party.selected_piece()
    };
    assert_eq!(go("left"), (0, 0));
    assert_eq!(
        [go("right"), go("right"), go("right")],
        [(0, 1), (0, 2), (1, 0)]
    );
    assert_eq!([go("right"), go("right")], [(1, 1), (1, 1)]);
    assert_eq!(
        [go("left"), go("left"), go("left")],
        [(1, 0), (0, 2), (0, 1)]
    );
    assert_eq!([go("down"), go("down"), go("up")], [(1, 0), (1, 0), (0, 0)]);
    // Space is for the timing only.
    party.press("space");
    assert_eq!(party.starts(), TIMES);
}

#[test]
fn words_are_changed_and_the_others_keep_their_times() {
    let mut party = Party::to_correct(with_music(60_000));
    party.press("down right");
    party.press(&command("e"));
    assert_eq!(party.field().as_deref(), Some("la la"));
    assert_eq!(party.page_keys(), [words::ENTER_KEY, words::ESCAPE_KEY]);
    // Every key is for the text, and none of them is for the page or the search.
    party.press("backspace o space x backspace backspace");
    assert_eq!(party.field().as_deref(), Some("la lo"));
    for key in ["backspace", "z", "o", "enter", "e"] {
        party.press(&command(key));
    }
    party.press("up tab shift-left shift-right");
    assert!(!party.cx.platform().did_prompt_for_paths());
    assert_eq!((party.step(), party.pieces().len()), (Some(Step::Check), 2));
    assert_eq!(party.field().as_deref(), Some("la lo"));
    party.press("enter");
    assert_eq!((party.field(), party.searched()), (None, String::new()));
    assert_eq!(party.pieces(), ["ข|นม|ใน", "la |lo"]);
    assert_eq!(party.starts(), TIMES);
    assert_eq!((party.step(), party.said()), (Some(Step::Check), None));

    // A new word has no time, so that is what comes next.
    party.press(&command("e"));
    party.cx.simulate_input(" oh");
    party.press("enter");
    assert_eq!(party.pieces()[1], "la |lo |oh");
    assert_eq!(
        (party.step(), party.next()),
        (Some(Step::Taps), Some((1, 2)))
    );
    assert_eq!(party.said().as_deref(), Some(words::NEW_WORDS.thai));
    assert!(!party.page_keys().contains(&words::SING_NOW_KEY));
    party.press(&command("enter"));
    assert_eq!(party.step(), Some(Step::Taps));
    party.press("enter");
    party.play(ms(3500));
    party.tap(ms(0));
    assert_eq!(party.starts(), [1000, 2000, 3000, 4000, 5000, 5500]);
    party.press(&command("enter"));
    assert_eq!(party.step(), Some(Step::Check));
    // Taking that tap back leads there again.
    party.press(&command("z"));
    assert_eq!(
        (party.step(), party.next()),
        (Some(Step::Taps), Some((1, 2)))
    );
}

#[test]
fn a_line_that_is_left_or_empty_stays_as_it_was() {
    let mut party = Party::to_correct(with_music(60_000));
    party.press(&command("e"));
    party.write("oh");
    party.press("escape");
    assert_eq!((party.step(), party.field()), (Some(Step::Check), None));
    party.press(&command("e"));
    party.press(&command("a"));
    party.press("backspace enter");
    assert_eq!(
        (party.pieces(), party.starts()),
        (
            vec!["ข|นม|ใน".to_owned(), "la |la".to_owned()],
            TIMES.to_vec()
        )
    );

    // The same before the timing, and never in a step that has no line to choose.
    party.press("escape shift-right");
    party.press(&command("e"));
    assert_eq!((party.field(), party.starts()), (None, TIMES.to_vec()));
    party.press("escape down");
    party.press(&command("enter"));
    assert_eq!(party.step(), Some(Step::Words), "Enter alone goes on here");
    party.press(&command("e"));
    party.write("oh no");
    party.press("enter");
    assert_eq!(
        (party.step(), &party.pieces()[1][..]),
        (Some(Step::Words), "oh |no")
    );
    assert_eq!(party.said(), None, "the timing is still to come");
    party.press("space");
    assert_eq!(
        party.pieces()[1],
        "o|h |no",
        "the keys are for the page again"
    );
    party.press(&command("backspace"));
    party.press(&command("e"));
    assert_eq!(party.field(), None, "there is no line");
}

/// The search takes much less.
#[test]
fn a_long_line_fits_into_its_field() {
    let long = "น้ำ".repeat(120);
    let mut party = Party::with_words(with_music(60_000), &long);
    party.press("escape");
    party.press(&command("e"));
    assert_eq!(party.field(), Some(long.clone()));
    party.press("enter");
    assert_eq!(party.pieces()[0].replace('|', ""), long);
}

#[test]
fn a_song_is_saved_and_can_be_sung_at_once() {
    let folder = with_music(60_000);
    let original = fs::read(music(&folder)).unwrap();
    let mut party = Party::to_save(folder);
    let songs = party.folder.songs();
    assert_eq!(party.form(), ("Wind".into(), String::new(), songs.clone()));
    party.press(&command("a"));
    party.press("backspace enter");
    assert_eq!(party.said().as_deref(), Some(words::NO_TITLE.thai));

    party.write("ลม หนาว");
    party.press("down up");
    assert_eq!(party.field().as_deref(), Some("ลม หนาว"));
    party.press("down");
    party.cx.simulate_input("Somebody");
    party.press("enter");
    party.wait_until(|party| party.invitation() == words::SONG_SAVED.thai);
    assert_eq!(party.page_keys(), [words::ENTER_KEY, words::ESCAPE_KEY]);
    assert_eq!(party.field(), None);
    party.press("right");
    assert_eq!(party.form().2, songs);
    let file = songs.join("Somebody - ลม หนาว.kar");
    assert!(file.is_file());
    assert_eq!(fs::read(music(&party.folder)).unwrap(), original);
    // The work is in the file now.
    let work = format!("tapped:{}", music(&party.folder).display());
    assert_eq!(party.has_kept(&work).as_deref(), Some(""));

    party.press("enter");
    party.wait_for("ลม หนาว");
    assert_eq!(party.step(), None);
    assert!(party.is_on_stage());
    party.press("escape");
    party.cx.simulate_input("Somebody");
    party.wait_until(|party| party.titles() == ["ลม หนาว"]);
}

#[test]
fn a_name_that_is_taken_changes_nothing() {
    let mut party = Party::to_save(with_music(60_000));
    let moon = party.folder.songs().join("Moon.kar");
    let before = fs::read(&moon).unwrap();
    party.write("Moon");
    party.press("enter");
    party.wait_until(|party| party.said().is_some());
    assert_eq!(party.said().as_deref(), Some(words::NAME_TAKEN.thai));
    assert_eq!(fs::read(&moon).unwrap(), before);
    party.save_as("Moon 2");
    assert!(party.folder.songs().join("Moon 2.kar").is_file());
}

#[test]
fn why_a_song_was_not_saved_is_said() {
    let mut party = Party::to_save(with_music(60_000));
    // The folder went away after the page had it.
    let songs = party.folder.songs();
    let away = party.folder.0.join("away");
    fs::rename(&songs, &away).unwrap();
    fs::write(&songs, "").unwrap();
    party.press("enter");
    party.wait_until(|party| party.said().is_some());
    assert_eq!(party.said().as_deref(), Some(words::SONG_NOT_SAVED.thai));
    fs::remove_file(&songs).unwrap();
    fs::rename(&away, &songs).unwrap();

    // A drive that is gone gets no folder in its place.
    fs::rename(&songs, &away).unwrap();
    party.press("up enter");
    party.wait_until(|party| party.said().is_some());
    assert_eq!(party.said().as_deref(), Some(words::SONG_NOT_SAVED.thai));
    assert!(!songs.exists());
    fs::rename(&away, &songs).unwrap();

    let file = music(&party.folder);
    let kept = fs::read(&file).unwrap();
    fs::remove_file(&file).unwrap();
    party.press("enter");
    let gone = Problem::Unreadable(std::io::ErrorKind::NotFound);
    let gone = words::trouble(Trouble::Song(gone.into())).thai;
    party.wait_until(|party| party.said().as_ref() == Some(&gone));
    fs::write(&file, kept).unwrap();

    // Words on the first tick are comments for other players.
    let mut party = Party::with_words(with_music(60_000), "la");
    party.press("enter");
    party.play(ms(10));
    party.tap(ms(0));
    party.press(&command("enter"));
    party.press("shift-left");
    assert_eq!(party.starts(), [0]);
    party.press(&command("enter"));
    party.press("enter");
    party.wait_until(|party| party.said().is_some());
    assert_eq!(party.said().as_deref(), Some(words::ALL_AT_START.thai));
}

#[test]
fn it_goes_into_the_folder_that_was_chosen() {
    let folder = with_music(60_000);
    let sound_font = folder.sound_font();
    // Nobody added a folder, so there is only the one of the app.
    let mut party = Party::start(folder, Some(sound_font), Arc::default());
    party.open_words();
    party.press("enter");
    party.tap_all();
    party.press(&command("enter"));
    party.press(&command("enter"));
    let own = party.folder.0.join("data/Songs");
    assert_eq!(party.form().2, own);
    let shown = |party: &mut Party| party.taps(|page, cx| page.folder(cx)).unwrap().unwrap();
    assert_eq!(shown(&mut party), words::OWN_FOLDER.thai);
    party.press("enter");
    party.wait_until(|party| party.taps(|page, _| page.saved_song()).unwrap().is_some());
    assert!(own.join("Wind.kar").is_file());
    party.press("escape");
    assert_eq!(party.step(), None);
    party.wait_until(|party| party.titles() == ["Wind"]);

    let mut party = Party::to_save(with_music(60_000));
    let (songs, own) = (party.folder.songs(), party.folder.0.join("data/Songs"));
    // In a row with a text, these keys are for the cursor.
    party.press("right");
    assert_eq!(party.form().2, songs);
    assert_eq!(shown(&mut party), songs.display().to_string());
    party.press("down down down");
    assert!(party.page_keys().contains(&words::ARROW_KEYS));
    for (key, folder) in [
        ("right", &own),
        ("right", &own),
        ("left", &songs),
        ("left", &songs),
    ] {
        party.press(key);
        assert_eq!(&party.form().2, folder, "{key}");
    }
    // The first song that is saved there brings the folder into the library.
    party.press("right enter");
    party.wait_until(|party| party.taps(|page, _| page.saved_song()).unwrap().is_some());
    party.press("escape");
    party.cx.simulate_input("Wind");
    party.wait_until(|party| party.titles() == ["Wind"]);
    // It is offered once, although the library has it too now.
    let window = party.window.clone();
    let folders = party.cx.read(|cx| {
        let host = window.read(cx).host.read(cx);
        host.folders_for(&own).0
    });
    assert_eq!(folders, [songs, own]);
}

#[test]
fn a_file_in_a_folder_of_the_library_is_saved_beside_it() {
    let folder = with_music(60_000);
    let inner = folder.songs().join("inner");
    fs::create_dir_all(&inner).unwrap();
    fs::rename(music(&folder), inner.join("Wind.mid")).unwrap();
    let mut party = Party::new(folder);
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        let host = window.read(cx).host.clone();
        host.update(cx, |host, _| host.add_folder(&inner));
    });
    let window = party.window.clone();
    party.wait_until(|party| {
        party
            .cx
            .read(|cx| window.read(cx).host.read(cx).folders().len())
            == 2
    });
    let host = party.window.clone();
    let (folders, nearest) = party.cx.read(|cx| {
        host.read(cx)
            .host
            .read(cx)
            .folders_for(&inner.join("Wind.mid"))
    });
    assert_eq!(folders[nearest], inner);
}

#[test]
fn a_song_that_was_saved_can_be_corrected() {
    let mut party = Party::to_save(with_music(60_000));
    party.save_as("Wind");
    let first = party.folder.songs().join("Wind.kar");
    let before = fs::read(&first).unwrap();
    party.press("escape");
    assert_eq!(party.step(), None);
    party.open_taps();
    party.wait_until(|party| party.step() == Some(Step::Check));
    assert_eq!(party.pieces(), ["ข|นม|ใน", "la |la"]);
    assert_eq!(party.starts(), TIMES);
    party.press("shift-right");
    // That is kept until it is saved, as always, and comes before what is in the file.
    party.press(&command("k"));
    party.open_taps();
    party.wait_until(|party| party.step() == Some(Step::Check));
    assert_eq!(party.starts()[0], 1050);
    party.press(&command("enter"));
    assert_eq!(party.form().0, "Wind");
    party.save_as("Wind 2");
    assert_eq!(fs::read(&first).unwrap(), before);
    party.press("escape");
    party.open_taps();
    party.wait_until(|party| party.step() == Some(Step::Check));
    assert_eq!(party.starts()[0], 1050);
    // Saved again without a change, it is the new file that comes next.
    party.press(&command("enter"));
    party.save_as("Wind 3");
    let third = party.folder.songs().join("Wind 3.kar");
    assert_eq!(party.has_kept("tapped").as_deref(), third.to_str());
}

/// The words are the ones that the stage shows.
#[test]
fn a_song_is_opened_in_the_encoding_that_was_chosen() {
    let folder = with_music(60_000);
    folder.add_song_with("Rain", "Somebody", 9000, &["สวัสดี"]);
    let mut party = Party::new(folder);
    let rain = party.folder.songs().join("Rain.kar");
    for (encoding, is_thai) in [(None, true), (Some("windows-874"), false)] {
        party.sing("Rain");
        let window = party.window.clone();
        party.cx.update(|_, cx| {
            let host = window.read(cx).host.clone();
            host.update(cx, |host, cx| host.choose_encoding(encoding, cx));
        });
        party.wait_until(|party| {
            let host = party.window.clone();
            party.cx.read(|cx| {
                let settings = host.read(cx).host.read(cx).song_settings();
                settings.is_some_and(|settings| settings.encoding.as_deref() == encoding)
            })
        });
        party.press(&command("right"));
        party.press("escape");
        party.open_taps();
        if party.step() == Some(Step::Song) {
            party.press("enter");
        } else {
            party.press("escape escape escape");
            party.press(&command("o"));
        }
        party.give_file(rain.clone());
        party.wait_until(|party| party.step() == Some(Step::Check));
        let text = party.pieces()[0].replace('|', "");
        assert_eq!(text == "สวัสดี", is_thai, "{text}");
        party.press(&command("k"));
    }
}

/// Somebody can go on while a slow disk has the file.
#[test]
fn work_that_goes_on_while_a_song_is_saved_is_kept() {
    let mut party = Party::to_save(with_music(60_000));
    let window = party.cx.windows()[0];
    // Nothing in the background runs between these keys.
    party.cx.dispatch_keystroke(window, key("enter"));
    assert_eq!(party.page_keys(), [words::ESCAPE_KEY]);
    for name in ["enter", "escape", "shift-right"] {
        party.cx.dispatch_keystroke(window, key(name));
    }
    // Another file is open by then, too.
    let main_window = party.window.clone();
    party.cx.update(|_, cx| {
        let host = main_window.read(cx).host.clone();
        host.update(cx, |host, _| host.set_setting("tapped", "another.mid"));
    });
    let file = party.folder.songs().join("Wind.kar");
    party.wait_until(|_| file.is_file());
    party.cx.run_until_parked();
    assert_eq!(party.has_kept("tapped").as_deref(), Some("another.mid"));
    assert_eq!(party.step(), Some(Step::Check));
    let work = format!("tapped:{}", music(&party.folder).display());
    assert!(party.has_kept(&work).unwrap().contains("1050,2000"));
}

/// The change is kept under the old file, so that one has to open again.
#[test]
fn a_change_made_while_a_song_is_saved_is_there_the_next_time() {
    let mut party = Party::to_save(with_music(60_000));
    let window = party.cx.windows()[0];
    for name in ["enter", "escape", "shift-right"] {
        party.cx.dispatch_keystroke(window, key(name));
    }
    let file = party.folder.songs().join("Wind.kar");
    party.wait_until(|_| file.is_file());
    party.cx.run_until_parked();
    party.press(&command("k"));
    assert_eq!(party.step(), None);
    party.open_taps();
    party.wait_until(|party| party.step() == Some(Step::Check));
    assert_eq!(party.starts()[0], 1050);
}

impl Party {
    /// How many songs that were made here a backup has with their files.
    fn made_in_backup(&mut self) -> usize {
        let window = self.window.clone();
        let backup = self
            .cx
            .read(|cx| window.read(cx).host.read(cx).back_up().unwrap());
        backup.wait(|_| true).unwrap().contents().made
    }
}

#[test]
fn a_song_that_is_saved_goes_into_a_backup() {
    let mut party = Party::to_save(with_music(60_000));
    assert_eq!(party.made_in_backup(), 0);
    party.save_as("Wind");
    assert_eq!(party.made_in_backup(), 1);
}

/// The library is closed for a moment then, and a slow disk can be done with the song just in that one.
#[test]
fn a_song_that_is_saved_while_a_backup_goes_in_is_in_the_library_after_it() {
    let mut party = Party::to_save(with_music(60_000));
    let window = party.window.clone();
    let host = party.cx.read(|cx| window.read(cx).host.clone());
    let own = party.folder.0.join("data/Songs");
    party.press("down down right");
    assert_eq!(party.form().2, own);
    let backup = party
        .cx
        .read(|cx| host.read(cx).back_up().unwrap())
        .wait(|_| true)
        .unwrap();
    party.cx.update(|_, cx| {
        host.update(cx, |host, cx| {
            assert!(host.bring_back(backup, cx));
            let song = OwnSong {
                music: PathBuf::from("Wind.mid"),
                length: ms(60_000),
                title: "Wind".into(),
                artist: String::new(),
                lyrics: Vec::new(),
                setting: "tapped:Wind.mid".into(),
                work: String::new(),
            };
            let path = own.join("Wind.kar");
            fs::create_dir_all(&own).unwrap();
            fs::copy(party.folder.songs().join("Moon.kar"), &path).unwrap();
            host.take_own_song(&song, &own, &path);
            assert!(!host.has_library());
        });
    });
    party.wait_until(Party::has_library);
    assert_eq!(party.made_in_backup(), 1);
    // Its folder came into the library with it.
    let song = own.join("Wind.kar");
    party.wait_until(|party| party.cx.read(|cx| host.read(cx).song(&song).is_some()));
}

/// The page with every step, drawn at the smallest size of the window.
#[test]
fn every_step_fits_into_the_smallest_window() {
    for language in [Language::Thai, Language::English] {
        let (mut party, mut screen) = taps::drawn_taps(language);
        party.press("enter");
        party.tap_all();
        party.press(&command("enter"));
        let window = Bounds::new(gpui::Point::default(), size(px(960.), px(600.)));
        let mut look = |party: &mut Party, name: &str, seen: &[&'static str]| {
            picture(party, &mut screen);
            for part in seen {
                let part = party.cx.debug_bounds(part).unwrap();
                assert!(window.contains(&part.origin), "{name}: {part:?}");
                assert!(part.right() <= window.right(), "{name}: {part:?}");
                assert!(part.bottom() <= window.bottom(), "{name}: {part:?}");
            }
            for key in party.page_keys() {
                let hint = format!("hint {key}").leak();
                let hint = party.cx.debug_bounds(hint).unwrap();
                assert!(hint.right() <= window.right(), "{name}: {key}");
                assert!(hint.bottom() <= window.bottom(), "{name}: {key}");
            }
        };
        let steps = ["step 0", "step 4", "foot"];
        party.press("right");
        look(&mut party, "correct", &steps);
        party.press("enter");
        party.play(ms(2500));
        look(&mut party, "listen", &steps);
        party.press(&command("e"));
        look(&mut party, "line", &steps);
        party.press("escape");
        party.press(&command("enter"));
        look(
            &mut party,
            "save",
            &["step 4", "row 0", "row 1", "row 2", "rights", "foot"],
        );
        let shown = picture(&mut party, &mut screen);
        let row = |party: &mut Party, name| party.cx.debug_bounds(name).unwrap();
        let (title, artist) = (row(&mut party, "row 0"), row(&mut party, "row 1"));
        assert!(shown.count(title, SURFACE) > shown.count(title, BACKGROUND));
        assert_eq!(shown.count(artist, SURFACE), 0);
        // The names of the rows have a column of their own.
        for name in ["value 0", "value 1", "value 2"] {
            let from_left = row(&mut party, name).left() - title.left();
            assert!(
                from_left > px(100.) && from_left < px(200.),
                "{from_left:?}"
            );
        }
        // A click goes to the row, too.
        let folder = party.cx.debug_bounds("row 2").unwrap().center();
        party.cx.simulate_click(folder, Modifiers::none());
        assert_eq!(party.field(), None);
        party.cx.simulate_click(artist.center(), Modifiers::none());
        assert_eq!(party.field().as_deref(), Some(""));
        assert!(title.size.height < px(60.), "{title:?}");
    }
}
