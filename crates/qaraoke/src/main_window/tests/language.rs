//! The interface in Thai and English.

use gpui::{TextRun, font};
use qaraoke_library::BackupContents;

use super::*;
use crate::backups::Failure;

fn room(language: Language) -> Arc<Mutex<Room>> {
    Arc::new(Mutex::new(Room {
        language,
        ..Room::default()
    }))
}

impl Party {
    fn language(&mut self) -> Language {
        self.cx.read(Language::current)
    }

    /// As the settings do it, without leaving the screen.
    fn change_language(&mut self, language: Language) {
        self.cx.update(|_, cx| language.show(cx));
        self.cx.run_until_parked();
    }

    fn stage_title(&mut self) -> Option<String> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let stage = window.read(cx).stage.as_ref()?;
            Some(stage.read(cx).title(cx))
        })
    }
}

#[test]
fn a_change_of_the_language_shows_at_once_during_a_song() {
    let folder = Folder::new();
    folder.add_song("รัก", "นักร้อง", 60_000);
    let mut party = Party::new(folder);
    party.sing("รัก");
    party.play(ms(1000));
    party.press("up");
    assert_eq!(party.value().as_deref(), Some("คีย์ +1"));
    let before = party.position();
    party.select_setting("ไทย");
    party.press("right");
    assert_eq!(party.selected_setting().as_deref(), Some("English"));
    assert_eq!(
        party.rows_from_speaker()[0],
        "* Same as the system (Laptop)"
    );
    party.press("escape");
    assert!(party.is_on_stage());
    assert_eq!(party.value().as_deref(), Some("Key +1"));

    // The song goes on, and what is its own stays.
    party.play(ms(500));
    assert_eq!(party.position(), before + ms(500));
    assert_eq!(party.stage_title().as_deref(), Some("รัก"));
    assert_eq!(party.first_words().as_deref(), Some("la รัก"));
    party.press(&command("i"));
    let choices = party.choices().unwrap();
    assert_eq!(choices[0], "* Automatic");
    let window = party.window.clone();
    let headings = party.cx.read(|cx| {
        let page = window.read(cx).song_page.as_ref().unwrap();
        page.read(cx).headings(cx)
    });
    // The encodings, and then the channels.
    assert_eq!(headings, ["Text", "", "", "Guide melody", ""]);
    party.change_language(Language::Thai);
    assert_eq!(party.choices().unwrap()[0], "* อัตโนมัติ");
}

#[test]
fn what_was_said_before_the_change_is_in_the_new_language_too() {
    let mut party = Party::new(two_songs());
    assert_eq!(party.notice().as_deref(), Some("เพิ่มแล้ว 2 เพลง"));
    party.change_language(Language::English);
    assert_eq!(party.notice().as_deref(), Some("Added 2 songs"));
    assert_eq!(party.foot().said.as_deref(), Some("Added 2 songs"));

    party.sing("Moon");
    party.lose_speaker();
    let text = words::trouble(Trouble::OutputLost);
    assert_eq!(party.stage_trouble(), Some(text.english));
    party.change_language(Language::Thai);
    assert_eq!(party.stage_trouble(), Some(text.thai));
}

#[test]
fn a_stage_that_waits_for_its_song_follows_the_language() {
    let mut party = Party::new(four_songs());
    party.sing("Moon");
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        window.update(cx, |window, cx| {
            let star = window.host.read(cx).search("Star")[0].path.clone();
            window.host.update(cx, |host, cx| host.sing(&star, cx));
            window.leave_stage(cx);
        });
        // Its file is read only when the test lets the app work again.
        let title = |cx: &App| window.read(cx).stage.as_ref().unwrap().read(cx).title(cx);
        assert_eq!(title(cx), "กำลังเปิด Star");
        Language::English.show(cx);
        assert_eq!(title(cx), "Opening Star");
    });
}

#[test]
fn the_first_start_follows_the_system_and_a_choice_wins() {
    use Language::{English, Thai};
    for (system, key, chosen) in [(Thai, "right", English), (English, "left", Thai)] {
        let mut party = Party::start(two_songs(), None, room(system));
        assert_eq!(party.language(), system);
        party.select_setting(words::language(system));
        party.press(key);
        assert_eq!(party.language(), chosen);
        // There is no third one.
        party.press(key);
        assert_eq!(party.language(), chosen);
        drop_party(party, |folder| {
            for system in Language::ALL {
                let copy = Folder::new();
                fs::create_dir_all(copy.0.join("data")).unwrap();
                let library = "data/library.db";
                fs::copy(folder.0.join(library), copy.0.join(library)).unwrap();
                let mut party = Party::start(copy, None, room(system));
                assert_eq!(party.language(), chosen, "on a system in {system:?}");
            }
        });
    }
}

#[test]
fn a_language_that_this_version_does_not_have_counts_as_no_choice() {
    let mut party = Party::start(two_songs(), None, room(Language::Thai));
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        let host = window.read(cx).host.clone();
        host.update(cx, |host, _| host.set_setting(LANGUAGE, "lo"));
    });
    drop_party(party, |folder| {
        let mut party = Party::start(folder, None, room(Language::Thai));
        assert_eq!(party.language(), Language::Thai);
    });
}

/// How wide a text is, for the size that the text around the lyrics has in the smallest window.
fn width(party: &mut Party, text: &str, size_of_text: f32) -> f32 {
    let text_size = theme::text_size(size(px(960.), px(600.))) * size_of_text;
    let run = TextRun {
        len: text.len(),
        font: font(theme::FONT),
        color: theme::Theme::Night.colors().text.into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let text = text.to_owned().into();
    let shaped = |window: &mut Window, _: &mut App| {
        let system = window.text_system();
        system.shape_line(text, text_size, &[run], None).width()
    };
    party.cx.update(shaped) / px(1.)
}

/// These texts take one line, and end in dots when there is no room.
#[test]
fn texts_of_one_line_have_room_in_the_smallest_window() {
    let mut party = Party::new(two_songs());
    let window = size(px(960.), px(600.));
    let text_size = theme::text_size(window) / px(1.);
    let corner = countdown::corner(window) / px(1.);
    let row = 960. - 2. * text_size;
    // The songs have the part of the window that the queue leaves.
    let skipped = 960. * 0.68 - 2. * text_size;
    let codes = [
        "too-large",
        "music-cut-off",
        "not-midi",
        "midi-kind",
        "no-notes",
        "no-lyrics",
        "words-missing",
        "times-missing",
        "words-cut-off",
        "times-cut-off",
        "words-after-music",
        "other-music",
        "not-a-song",
        "name",
        "panic",
        "plugin-off",
        "plugin-steps",
        "plugin-memory",
        "plugin-stopped",
        "plugin-answer",
        "plugin-song",
        "plugin-refused",
        "unreadable",
    ];
    let mut tight = Vec::new();
    for language in Language::ALL {
        party.change_language(language);
        party.select_setting(words::language(language));
        let settings = party.settings().unwrap();
        let ends = party.cx.read(|cx| settings.read(cx).ends_of_rows(cx));
        let others = [
            words::END_TEST,
            words::CLEAR,
            words::ENCODING,
            words::GUIDE,
            words::REMOVE_FOLDER,
            words::COPIED,
            words::PUT_IN,
            words::SAVED,
        ];
        let others = others.map(|text| (*text.of(language)).to_owned());
        let away = words::songs_in(10_000, false).of(language).clone();
        let ends = ends.into_iter().flatten().chain(others).chain([away]);
        let mut texts: Vec<(String, f32, f32)> = ends.map(|text| (text, 1., row * 0.25)).collect();
        // Between the two ends of a row, with a gap on each side.
        let middle = row * 0.5 - 2. * text_size;
        for text in [
            words::SPEAKER_AWAY,
            words::MICROPHONE_AWAY,
            words::TRY,
            words::NO_FILE,
            words::CLEAR_HISTORY,
            words::CLEAR_HISTORY_QUESTION,
            words::NO_HISTORY,
            words::ONLY_DISPLAY,
            words::LICENSES,
            words::NO_NEW_SONGS,
            words::YOUR_PICTURE,
            words::OPENING,
            words::SAVE_BACKUP,
            words::BRING_BACK,
            words::BROUGHT_BACK,
        ] {
            texts.push(((*text.of(language)).to_owned(), 1., middle));
        }
        let progress = qaraoke_library::ScanProgress {
            songs: 10_000,
            added: 10_000,
            skipped: 1000,
        };
        let backup = BackupContents {
            favourites: 1000,
            sung: 10_000,
            names: 100,
            ..BackupContents::default()
        };
        for text in [
            words::scanning(ScanProgress {
                songs: 999_999,
                ..progress
            }),
            words::found(progress),
            words::remove_folder_question("Karaoke"),
            words::in_backup(&backup),
            words::backup_question(&backup),
        ] {
            texts.push((text.of(language).clone(), 1., middle));
        }
        // Alone in its line at the bottom.
        let left_out = [(1, 0), (0, 1000)].map(|(unread, unknown)| BackupContents {
            unread,
            unknown,
            ..backup
        });
        let left_out = left_out.map(|contents| words::left_out(&contents).unwrap());
        let failures = Failure::ALL.map(|failure| words::no_backup(failure).into());
        let made = words::made_in_backup(&BackupContents {
            made: 100,
            ..backup
        });
        for text in left_out.into_iter().chain(failures).chain(made) {
            texts.push((text.of(language).clone(), 1., row));
        }
        let codes = codes.map(|code| words::reason(code).of(language).clone());
        texts.extend(codes.map(|text| (text, 1., skipped * 0.5)));
        let values = [words::no_guide(), words::guide(false), words::speed(150)];
        let values = values.map(|text| text.of(language).clone());
        texts.extend(values.map(|text| (text, 1.5, 960. - 2. * corner)));
        // Its own line at the bottom, over the keys.
        let new = words::updated(words::NEW.0).of(language).clone();
        texts.push((new, 1., row));
        let search = (*words::SEARCH.of(language)).to_owned();
        texts.push((search, 1.5, 960. - text_size - corner));
        for (text, size_of_text, room) in texts {
            let width = width(&mut party, &text, size_of_text);
            if width > room {
                tight.push(format!("{text}: {width} of {room}"));
            }
        }
    }
    assert_eq!(tight, Vec::<String>::new());
}

/// Each language in a window whose title bar the system draws, and in one where the app does and has less room.
pub(super) fn with_and_without_bar() -> impl Iterator<Item = (Language, bool)> {
    let both = |language| [(language, false), (language, true)];
    Language::ALL.into_iter().flat_map(both)
}

/// Every key of the row at the bottom, whichever of them are there now.
fn hints_in_sight(party: &mut Party, screen: &mut OffScreenApp) -> usize {
    // Drawing it says where everything is.
    picture(party, screen);
    let keys = [
        words::ENTER_KEY,
        words::SPACE_KEY,
        words::ESCAPE_KEY,
        words::TAB_KEY,
        words::ADD_FOLDER_KEY,
        words::SING_NOW_KEY,
        words::NEXT_KEY,
        words::MOVE_KEYS,
        words::REMOVE_KEY,
        words::SKIPPED_KEY,
        words::FAVOURITE_KEY,
        words::LIST_KEYS,
        words::SONG_SETTINGS_KEY,
        words::SETTINGS_KEY,
        words::PUT_WORDS_KEY,
        words::ARROW_KEYS,
        words::KEY_KEYS,
    ];
    let mut seen = 0;
    for key in keys {
        let name: &'static str = format!("hint {key}").leak();
        if let Some(hint) = party.cx.debug_bounds(name) {
            assert!(
                hint.left() >= px(0.) && hint.right() <= px(960.),
                "{name}: {hint:?}"
            );
            assert!(hint.bottom() <= px(600.), "{name}: {hint:?}");
            seen += 1;
        }
    }
    seen
}

#[test]
fn no_key_at_the_bottom_is_cut_off_in_the_smallest_window() {
    for (language, has_bar) in with_and_without_bar() {
        let folder = four_songs();
        fs::write(folder.songs().join("1001.mid"), "").unwrap();
        let (mut party, mut screen) = drawn_party_in(folder, room(language));
        if has_bar {
            party.draw_title_bar();
        }
        party.use_sound_font();
        party.add_folder();
        // Enter, favourites, the lists, a folder, words on a file, the settings and the skipped files.
        assert_eq!(hints_in_sight(&mut party, &mut screen), 7);
        party.end_song_before(&["Star", "Rain"]);
        assert!(party.sees_break());
        assert_eq!(hints_in_sight(&mut party, &mut screen), 2);
        party.press("escape");
        // The next song, two ways to choose, the queue, and back.
        assert_eq!(hints_in_sight(&mut party, &mut screen), 5);
        party.press("tab");
        assert_eq!(hints_in_sight(&mut party, &mut screen), 6);
        party.press(&command(","));
        assert_eq!(hints_in_sight(&mut party, &mut screen), 3);
    }
}

/// The line about a scan has as much room as its text needs, in the smallest window and in the one of the first start.
#[track_caller]
fn sees_whole_scan(party: &mut Party, screen: &mut OffScreenApp) {
    let smallest = size(px(960.), px(600.));
    for window in [smallest, size(px(1280.), px(800.))] {
        party.cx.simulate_resize(window);
        picture(party, screen);
        let text = party.foot().busy.unwrap();
        // Without the title bar, as the picker does it.
        let room = party.cx.update(|window, _| crate::title_bar::room(window));
        let needed = width(
            party,
            &text,
            theme::text_size(room) / theme::text_size(smallest),
        );
        let line = party.cx.debug_bounds("busy").unwrap();
        // Its place is rounded to whole pixels.
        assert!(
            line.size.width / px(1.) > needed - 1.,
            "{text}: {line:?} of {needed}"
        );
        assert!(
            line.left() >= px(0.) && line.right() <= window.width,
            "{text}: {line:?}"
        );
        assert!(line.bottom() <= window.height, "{text}: {line:?}");
    }
}

#[test]
fn a_large_number_of_songs_found_is_not_cut_off() {
    for (language, has_bar) in with_and_without_bar() {
        let folder = four_songs();
        fs::write(folder.songs().join("1001.mid"), "").unwrap();
        let (mut party, mut screen) = drawn_party_in(folder, room(language));
        if has_bar {
            party.draw_title_bar();
        }
        party.use_sound_font();
        party.add_folder();
        let window = party.window.clone();
        party.cx.update(|_, cx| {
            let host = window.read(cx).host.clone();
            host.update(cx, |host, cx| {
                host.large_scan = Some(ScanProgress {
                    songs: 999_999,
                    ..ScanProgress::default()
                });
                cx.notify();
            });
        });
        // Nobody sings, so most of the keys are there.
        sees_whole_scan(&mut party, &mut screen);
        party.end_song_before(&["Star", "Rain"]);
        party.press("escape");
        sees_whole_scan(&mut party, &mut screen);
        // The keys of the queue.
        party.press("tab");
        sees_whole_scan(&mut party, &mut screen);
    }
}

#[test]
fn no_key_of_the_stage_is_cut_off_on_the_picker_in_the_smallest_window() {
    for (language, has_bar) in with_and_without_bar() {
        let folder = four_songs();
        fs::write(folder.songs().join("1001.mid"), "").unwrap();
        let (mut party, mut screen) = drawn_party_in(folder, room(language));
        if has_bar {
            party.draw_title_bar();
        }
        party.use_sound_font();
        party.add_folder();
        party.move_to_tv();
        party.end_song_before(&["Star", "Rain"]);
        party.go_to_stage();
        // Start, wait, and back to the songs.
        assert_eq!(hints_in_sight(&mut party, &mut screen), 3);
        party.press("enter");
        party.wait_for("Star");
        // The news of a scan come with the key for the skipped files, which is none of the stage.
        party.press("escape");
        party.folder.add_song("Wind", "", 1000);
        party.add_folder();
        assert!(party.notice().is_some());
        party.go_to_stage();
        // Pause, the key, the page of the song, and back.
        assert_eq!(hints_in_sight(&mut party, &mut screen), 4);
    }
}

#[test]
fn the_bar_with_the_next_song_follows_the_language() {
    let mut party = Party::new(four_songs());
    party.end_song_before(&["Star"]);
    party.press("escape");
    for (language, start) in [
        (Language::Thai, "เริ่มใน "),
        (Language::English, "Starts in "),
    ] {
        party.change_language(language);
        let (title, text) = party.bar().unwrap();
        assert_eq!(title, "Star");
        assert!(text.starts_with(start), "{text}");
    }
}
