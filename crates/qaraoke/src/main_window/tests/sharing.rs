//! The folder that keeps several computers the same: chosen, asked about, stopped and deleted.

use qaraoke_library::SyncFailure;

use super::{summary::short_songs, *};
use crate::host::{NotShared, SharingNow};

const SHARE: &str = words::SHARE_FOLDER.thai;
const DELETE: &str = words::DELETE_SHARED.thai;

impl Party {
    fn sharing<T>(&mut self, read: impl FnOnce(SharingNow, Option<NotShared>) -> T) -> T {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let host = window.read(cx).host.read(cx);
            read(host.sharing(), host.not_shared())
        })
    }

    fn is_sharing(&mut self) -> bool {
        self.sharing(|now, _| matches!(now, SharingNow::On(_)))
    }

    /// Chooses the folder and waits for the question, or for the reason why there is none.
    fn choose_shared(&mut self, folder: &Path) -> String {
        self.select_setting(SHARE);
        self.press("enter");
        let folder = folder.to_owned();
        self.cx.platform().simulate_path_prompt_response(|options| {
            assert!(options.directories && !options.multiple && !options.files);
            Some(vec![folder])
        });
        self.wait_until(|party| party.sharing(|now, _| now != SharingNow::Reading));
        self.selected_setting().unwrap()
    }

    fn share(&mut self, folder: &Path) {
        self.choose_shared(folder);
        self.press("enter");
        self.wait_until(Self::is_sharing);
    }

    fn about_setting(&mut self) -> Option<String> {
        let page = self.settings().unwrap();
        self.cx.read(|cx| page.read(cx).about_selected(cx))
    }

    fn times_sung(&mut self) -> usize {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let night = window.read(cx).host.read(cx).night();
            night.map_or(0, |night| night.songs())
        })
    }
}

/// A folder that two computers have.
fn shared() -> Folder {
    let folder = Folder::new();
    fs::remove_file(folder.sound_font()).unwrap();
    fs::remove_dir(folder.songs()).unwrap();
    fs::write(folder.0.join("Letter.txt"), "to somebody").unwrap();
    folder
}

/// The files of ours in it.
fn files(folder: &Folder) -> Vec<String> {
    let letter = fs::read_to_string(folder.0.join("Letter.txt")).unwrap();
    assert_eq!(letter, "to somebody");
    let names = fs::read_dir(&folder.0).unwrap();
    let names = names.map(|entry| entry.unwrap().file_name().into_string().unwrap());
    names.filter(|name| name != "Letter.txt").collect()
}

/// A computer where Moon was sung, and that shares the folder.
fn first(folder: &Folder) -> Party {
    let mut party = Party::new(short_songs());
    party.sing_through("Moon");
    party.share(&folder.0);
    party
}

#[test]
fn a_second_computer_asks_before_anything_goes_into_the_folder() {
    let folder = shared();
    let _one = first(&folder);
    let before = files(&folder);
    assert_eq!(before.len(), 1);

    let mut two = Party::new(short_songs());
    let question = two.choose_shared(&folder.0);
    assert_eq!(question, "จะได้เพิ่ม เพลงโปรด 0 ร้อง 1 ครั้ง ชื่อคน 0");
    // That names go along has to be read, whatever else does not work.
    assert_eq!(
        two.about_setting().as_deref(),
        Some(words::NAMES_GO_ALONG.thai)
    );
    // Another row means no.
    two.press("up down");
    assert_eq!(two.selected_setting().as_deref(), Some(SHARE));
    assert_eq!((files(&folder), two.times_sung()), (before, 0));
    // So does a page that was closed.
    two.choose_shared(&folder.0);
    two.press("escape");
    two.select_setting(SHARE);

    two.share(&folder.0);
    two.wait_until(|party| party.times_sung() == 1);
    assert_eq!(files(&folder).len(), 2);
    assert_eq!(two.settings_said(), None);
    let row = two.selected_setting().unwrap();
    assert_eq!(row, format!("* {}", folder.0.display()));
}

#[test]
fn what_was_sung_today_is_there_at_the_next_start_of_the_other_one() {
    // However the app ends.
    for closes_window in [true, false] {
        let folder = shared();
        let one = first(&folder);
        let mut two = Party::new(short_songs());
        two.share(&folder.0);
        two.press("escape");
        two.sing_through("Sun");
        end_app(two, closes_window);
        drop_party(one, |songs| {
            let mut one = Party::start(songs, None, Arc::default());
            one.wait_until(|party| {
                // News is taken in at most ten times a second.
                party.play(ms(200));
                party.times_sung() == 2
            });
            assert!(one.is_sharing());
        });
    }
}

#[test]
fn a_song_that_is_on_goes_before_what_comes_in() {
    let folder = shared();
    let _one = first(&folder);
    let mut two = Party::new(short_songs());
    assert!(two.choose_shared(&folder.0).starts_with("จะได้เพิ่ม"));
    let window = two.window.clone();
    let path = two.folder.songs().join("Rest.kar");
    two.cx.update(|_, cx| {
        let host = window.read(cx).host.clone();
        host.update(cx, |host, cx| host.sing(&path, cx));
        host.update(cx, Host::begin_to_share);
        assert_eq!(host.read(cx).not_shared(), Some(NotShared::Singing));
        assert!(matches!(host.read(cx).sharing(), SharingNow::Asking(_)));
        // Whoever goes on has read why.
        host.update(cx, |host, _| host.go_on_sharing());
        assert_eq!(host.read(cx).not_shared(), None);
        assert!(matches!(host.read(cx).sharing(), SharingNow::Off));
    });
    assert_eq!(files(&folder).len(), 1);
}

#[test]
fn what_the_look_found_waits_for_the_end_of_the_song() {
    let folder = shared();
    let mut one = first(&folder);
    let mut two = Party::new(short_songs());
    two.share(&folder.0);
    two.press("escape");
    two.sing_through("Sun");
    end_app(two, true);

    let path = one.folder.songs().join("Rest.kar");
    one.on_host(|host, cx| {
        host.sing(&path, cx);
        host.look_at_shared(cx);
    });
    one.wait_until(|party| party.on_host(|host, _| host.has_found()));
    assert_eq!(one.times_sung(), 1);
    one.on_host(|host, cx| host.skip(cx));
    one.wait_until(|party| {
        party.play(ms(200));
        party.times_sung() == 2
    });
    assert!(!one.on_host(|host, _| host.has_found()));
}

#[test]
fn while_the_folder_is_read_the_row_says_so_and_does_nothing() {
    let folder = shared();
    let _one = first(&folder);
    let mut two = Party::new(short_songs());
    two.select_setting(SHARE);
    let window = two.window.clone();
    let page = two.settings().unwrap();
    // The answer of a thread cannot come in before the end of this.
    two.cx.update(|_, cx| {
        let host = window.read(cx).host.clone();
        host.update(cx, |host, cx| host.read_shared(folder.0.clone(), cx));
        for _ in 0..2 {
            assert!(matches!(host.read(cx).sharing(), SharingNow::Reading));
            let row = page.read(cx).selected_row(cx);
            assert_eq!(row.as_deref(), Some(words::OPENING.thai));
            page.update(cx, |page, cx| page.choose(cx));
        }
    });
    two.wait_until(|party| party.sharing(|now, _| matches!(now, SharingNow::Asking(_))));
}

#[test]
fn without_a_folder_nothing_begins_or_ends() {
    let mut party = Party::new(two_songs());
    party.select_setting(SHARE);
    party.press("enter");
    // Somebody closes the window for the folder.
    party.cx.platform().simulate_path_prompt_response(|_| None);
    party.cx.run_until_parked();
    let nothing = |party: &mut Party| {
        let window = party.window.clone();
        party.cx.update(|_, cx| {
            let host = window.read(cx).host.clone();
            host.update(cx, Host::begin_to_share);
            host.update(cx, Host::delete_shared);
            let now = (host.read(cx).sharing(), host.read(cx).not_shared());
            assert_eq!(now, (SharingNow::Off, None));
        });
    };
    nothing(&mut party);

    // Another app has the library.
    let folder = Folder::new();
    let first = Party::start(folder, None, Arc::default());
    let mut second = Party::open(Folder(first.folder.0.clone()), None, Arc::default());
    second.wait_until(|party| party.on_host(|host, _| host.library_trouble().is_some()));
    nothing(&mut second);
    let window = second.window.clone();
    second.cx.update(|_, cx| {
        let host = window.read(cx).host.clone();
        host.update(cx, |host, cx| host.read_shared(PathBuf::from("/"), cx));
        host.update(cx, Host::stop_sharing);
        assert_eq!(host.read(cx).sharing(), SharingNow::Off);
    });
}

#[test]
fn stopping_and_deleting_ask_first() {
    let folder = shared();
    let mut one = first(&folder);
    let mut two = Party::new(short_songs());
    two.share(&folder.0);
    assert_eq!(files(&folder).len(), 2);

    let row = two.selected_setting().unwrap();
    let names = words::NAMES_GO_ALONG.thai;
    assert_eq!(two.about_setting().as_deref(), Some(names));
    two.press("enter");
    let question = words::STOP_SHARING_QUESTION.thai;
    assert_eq!(two.selected_setting().as_deref(), Some(question));
    let about = words::DELETED_FILES_STAY.thai;
    assert_eq!(two.about_setting().as_deref(), Some(about));
    two.press("up down");
    assert_eq!(two.selected_setting().unwrap(), row);
    two.press("enter enter");
    two.wait_until(|party| party.sharing(|now, _| now == SharingNow::Off));
    assert_eq!(files(&folder).len(), 1);
    assert_eq!(two.times_sung(), 1);
    assert!(!two.rows().contains(&DELETE.to_owned()));

    two.share(&folder.0);
    one.select_setting(DELETE);
    one.press("enter");
    let question = words::DELETE_SHARED_QUESTION.thai;
    assert_eq!(one.selected_setting().as_deref(), Some(question));
    let about = words::DELETED_FILES_STAY.thai;
    assert_eq!(one.about_setting().as_deref(), Some(about));
    one.press("up down");
    assert_eq!(files(&folder).len(), 2);
    one.press("enter enter");
    one.wait_until(|party| party.sharing(|now, _| now == SharingNow::Deleted));
    let left = files(&folder);
    assert!(left.len() == 1 && left[0].starts_with("Qaraoke deleted "));
    assert_eq!((one.times_sung(), one.settings_said()), (1, None));
    assert!(one.rows().contains(&SHARE.to_owned()));

    // The other one hears of it at its next start, and writes nothing at its end.
    drop_party(two, |songs| {
        assert_eq!(files(&folder), left);
        let mut two = Party::start(songs, None, Arc::default());
        two.wait_until(|party| party.sharing(|_, why| why == Some(NotShared::Ended)));
        two.wait_until(|party| party.sharing(|now, _| now == SharingNow::Off));
        assert_eq!(files(&folder), left);
        assert_eq!(two.times_sung(), 1);
    });
}

#[test]
fn a_folder_that_is_gone_or_has_a_broken_file_is_a_sentence_in_the_settings_only() {
    let folder = shared();
    let one = first(&folder);
    let said = |why| Some(words::not_shared(why).thai.to_owned());
    fs::write(folder.0.join("Qaraoke 0000000a.sync"), "broken").unwrap();
    let mut two = Party::new(short_songs());
    two.choose_shared(&folder.0);
    let broken = NotShared::File(qaraoke_library::SyncTrouble::Broken);
    // Both have to be read before the next Enter.
    assert_eq!(two.settings_said(), said(broken));
    let names = words::NAMES_GO_ALONG.thai;
    assert_eq!(two.about_setting().as_deref(), Some(names));
    two.press("enter");
    two.wait_until(Party::is_sharing);
    two.wait_until(|party| party.sharing(|_, why| why == Some(broken)));
    assert_eq!(two.settings_said(), said(broken));
    // Nothing waits for an answer now, so only the trouble is there.
    assert_eq!(two.about_setting(), None);

    let away = folder.0.with_extension("away");
    fs::rename(&folder.0, &away).unwrap();
    let mut three = Party::new(short_songs());
    assert_eq!(three.choose_shared(&folder.0), SHARE);
    assert_eq!(
        three.settings_said(),
        said(NotShared::Failed(SyncFailure::Folder))
    );
    drop_party(one, |songs| {
        let mut one = Party::start(songs, None, Arc::default());
        one.wait_until(|party| party.sharing(|_, why| why.is_some()));
        assert_eq!(one.notice(), None);
        one.select_setting(DELETE);
        assert_eq!(
            one.settings_said(),
            said(NotShared::Failed(SyncFailure::Folder))
        );
        // It cannot delete anything there either, and does not say that it did.
        one.press("enter enter");
        one.wait_until(|party| party.sharing(|_, why| why == Some(NotShared::NotDeleted)));
        assert!(one.is_sharing());
        // What cannot be reached stays there when somebody stops, and the row says so.
        one.press("up enter enter");
        one.wait_until(|party| party.sharing(|now, _| now == SharingNow::Off));
        assert_eq!(one.settings_said(), said(NotShared::NotDeleted));
    });
    fs::rename(away, &folder.0).unwrap();
}

#[test]
fn every_reason_has_a_sentence() {
    let texts = NotShared::ALL.map(|why| words::not_shared(why).english);
    let all: std::collections::BTreeSet<_> = texts.iter().collect();
    assert_eq!(all.len(), texts.len());
}

/// Puts something there that belongs to the file of the only computer, and that nobody can delete as a file.
fn stuck(folder: &Folder) -> PathBuf {
    let file = files(folder).remove(0);
    let stuck = folder.0.join(file.replace(".sync", " 2.sync"));
    fs::create_dir(&stuck).unwrap();
    stuck
}

#[test]
fn a_file_that_stays_behind_is_told_and_goes_at_a_later_start() {
    let folder = shared();
    let mut one = first(&folder);
    let file = files(&folder).remove(0);
    let stuck = stuck(&folder);
    one.press("enter enter");
    one.wait_until(|party| party.sharing(|now, _| now == SharingNow::Off));
    assert!(one.sharing(|_, why| why == Some(NotShared::NotDeleted)));
    drop_party(one, |songs| {
        let mut one = Party::start(songs, None, Arc::default());
        one.wait_until(|party| party.sharing(|_, why| why == Some(NotShared::NotDeleted)));
        assert!(one.sharing(|now, _| now == SharingNow::Off));
        fs::remove_dir(&stuck).unwrap();
        // A service brings it back.
        fs::write(folder.0.join(file), "names").unwrap();
        drop_party(one, |songs| {
            let mut one = Party::start(songs, None, Arc::default());
            one.wait_until(|_| files(&folder).is_empty());
            assert!(one.sharing(|_, why| why.is_none()));
        });
    });
}

#[test]
fn a_file_that_stays_behind_after_a_notice_is_told_too() {
    let folder = shared();
    let one = first(&folder);
    let _stuck = stuck(&folder);
    let notice = folder.0.join("Qaraoke deleted 000000a1.sync");
    fs::write(notice, "").unwrap();
    drop_party(one, |songs| {
        let mut one = Party::start(songs, None, Arc::default());
        one.wait_until(|party| party.sharing(|_, why| why == Some(NotShared::NotDeleted)));
        one.wait_until(|party| party.sharing(|now, _| now == SharingNow::Off));
    });
}

#[test]
fn whoever_lets_a_file_be_that_stays_behind_hears_no_more_of_it() {
    let folder = shared();
    let mut one = first(&folder);
    let _stuck = stuck(&folder);
    let forget = words::FORGET_LEFT.thai;
    assert!(!one.rows().contains(&forget.to_owned()));
    one.press("enter enter");
    one.wait_until(|party| party.on_host(|host, _| host.has_left()));
    drop_party(one, |songs| {
        let mut one = Party::start(songs, None, Arc::default());
        one.wait_until(|party| party.on_host(|host, _| host.has_left()));
        one.select_setting(forget);
        one.press("enter");
        let question = words::FORGET_LEFT_QUESTION.thai;
        assert_eq!(one.selected_setting().as_deref(), Some(question));
        // Another row means no.
        one.press("up down");
        assert_eq!(one.selected_setting().as_deref(), Some(forget));
        assert!(one.settings_said().is_some());
        one.press("enter enter");
        assert!(!one.rows().contains(&forget.to_owned()));
        assert_eq!(one.settings_said(), None);
        drop_party(one, |songs| {
            let mut one = Party::start(songs, None, Arc::default());
            let left = one.on_host(|host, _| host.library_mut().unwrap().take_left().len());
            assert_eq!(left, 0);
        });
    });
}

/// It can be a lot, and the end does not wait for it.
#[test]
fn what_could_not_go_in_yet_waits_for_the_next_start() {
    let folder = shared();
    let mut one = first(&folder);
    let mut two = Party::new(short_songs());
    two.share(&folder.0);
    two.press("escape");
    two.sing_through("Sun");
    end_app(two, true);
    let path = one.folder.songs().join("Rest.kar");
    one.on_host(|host, cx| {
        host.sing(&path, cx);
        host.look_at_shared(cx);
    });
    one.wait_until(|party| party.on_host(|host, _| host.has_found()));
    let away = folder.0.with_extension("away");
    let songs = end_app(one, true);
    fs::rename(&folder.0, &away).unwrap();
    let mut one = Party::start(songs, None, Arc::default());
    one.wait_until(|party| party.sharing(|_, why| why.is_some()));
    assert_eq!(one.times_sung(), 1);
    fs::rename(away, &folder.0).unwrap();
}

/// The sentence about the names takes a row away from the list.
#[test]
fn the_question_is_in_sight_above_the_sentence_about_it() {
    let folder = shared();
    let (mut party, mut screen) = drawn_party(two_songs());
    party.select_setting(SHARE);
    // It is the last one in sight.
    picture(&mut party, &mut screen);
    party.choose_shared(&folder.0);
    picture(&mut party, &mut screen);
    let place = party
        .rows()
        .iter()
        .position(|row| row.starts_with("จะได้เพิ่ม"));
    let row = format!("setting {}", place.unwrap());
    let row = party.cx.debug_bounds(String::leak(row)).unwrap();
    let foot = party.cx.debug_bounds("foot").unwrap();
    assert!(row.bottom() <= foot.top(), "{row:?} {foot:?}");
}

/// Somebody looks around in the settings while something goes on in the background.
#[test]
fn the_rows_stay_where_somebody_scrolled_them() {
    let (mut party, mut screen) = drawn_party(two_songs());
    party.select_setting(SHARE);
    picture(&mut party, &mut screen);
    assert!(party.cx.debug_bounds("setting 0").is_none());
    let position = gpui::point(px(480.), px(300.));
    party
        .cx
        .simulate_mouse_move(position, None, gpui::Modifiers::default());
    party.cx.simulate_event(gpui::ScrollEvent {
        position,
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(5000.))),
        ..Default::default()
    });
    picture(&mut party, &mut screen);
    assert!(party.cx.debug_bounds("setting 0").is_some());
    party.on_host(|_, cx| cx.notify());
    picture(&mut party, &mut screen);
    assert!(party.cx.debug_bounds("setting 0").is_some());
}

#[test]
fn a_long_path_shows_its_end() {
    let folder = shared();
    let (mut party, mut screen) = drawn_party(two_songs());
    let mut drawn = Vec::new();
    for end in ["one", "two"] {
        let long = folder.0.join("a".repeat(150)).join(end);
        fs::create_dir_all(&long).unwrap();
        party.share(&long);
        // The selected row has other colours.
        party.press("up");
        let shown = picture(&mut party, &mut screen);
        party.press("down");
        let rows = party.rows();
        let place = rows.iter().position(|row| row.ends_with(end)).unwrap();
        let row = String::leak(format!("setting {place}"));
        drawn.push(shown.places(party.cx.debug_bounds(row).unwrap(), TEXT));
        party.press("enter enter");
        party.wait_until(|party| party.sharing(|now, _| now == SharingNow::Off));
    }
    assert!(drawn[0].iter().any(|row| !row.is_empty()));
    assert!(drawn[0] != drawn[1]);
}
