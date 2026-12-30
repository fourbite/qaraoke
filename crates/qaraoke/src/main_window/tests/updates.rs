//! When the app looks for a newer version, when it installs one, and what it says about it.

use std::sync::{Weak, atomic::AtomicBool};

use super::{
    speaker::open_speakers,
    summary::{key_for_it, short_songs},
    *,
};
use crate::updates::UpdateTrouble;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// A place with newer versions that never goes over the network.
struct TestUpdates {
    found: Mutex<Result<bool, UpdateTrouble>>,
    is_on: AtomicBool,
    looks: AtomicU32,
    installed: AtomicU32,
    /// The room with the speaker, and how many speakers were open in it at the last installation.
    room: Mutex<Weak<Mutex<Room>>>,
    open_speakers: AtomicU32,
}

impl Default for TestUpdates {
    fn default() -> Self {
        Self {
            found: Mutex::new(Ok(true)),
            is_on: AtomicBool::new(false),
            looks: AtomicU32::new(0),
            installed: AtomicU32::new(0),
            room: Mutex::default(),
            open_speakers: AtomicU32::new(0),
        }
    }
}

impl Updates for TestUpdates {
    fn set_on(&self, is_on: bool) {
        self.is_on.store(is_on, Ordering::Relaxed);
    }

    fn fetch(&self) -> Result<bool, UpdateTrouble> {
        assert!(self.is_on.load(Ordering::Relaxed), "nobody allowed this");
        self.looks.fetch_add(1, Ordering::Relaxed);
        *self.found.lock().unwrap()
    }

    fn install(&self) {
        self.installed.fetch_add(1, Ordering::Relaxed);
        let room = self.room.lock().unwrap().upgrade();
        let open = room.map_or(0, |room| open_speakers(&room));
        self.open_speakers.store(open as u32, Ordering::Relaxed);
    }
}

impl TestUpdates {
    fn looks(&self) -> u32 {
        self.looks.load(Ordering::Relaxed)
    }

    fn installed(&self) -> u32 {
        self.installed.load(Ordering::Relaxed)
    }
}

fn room(updates: &Arc<TestUpdates>) -> Arc<Mutex<Room>> {
    let room = Room {
        updates: Ok(updates.clone()),
        ..Room::default()
    };
    let room = Arc::new(Mutex::new(room));
    *updates.room.lock().unwrap() = Arc::downgrade(&room);
    room
}

impl Party {
    fn kept(&mut self, name: &str) -> Option<String> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let host = window.read(cx).host.read(cx);
            host.setting(name).map(str::to_owned)
        })
    }

    fn keep(&mut self, name: &str, value: &str) {
        let window = self.window.clone();
        self.cx.update(|_, cx| {
            let host = window.read(cx).host.clone();
            host.update(cx, |host, _| host.set_setting(name, value));
        });
    }

    fn row_of_updates(&mut self) -> String {
        self.press(&command(","));
        let page = self.settings().unwrap();
        let headings = self.cx.read(|cx| page.read(cx).ends_of_rows(cx));
        let is_updates = |row: &[String; 2]| row[0] == words::UPDATES.thai;
        let place = headings.iter().position(is_updates).unwrap();
        assert_eq!(headings[place + 1][0], words::ABOUT.thai, "the version");
        let row = self.rows()[place].clone();
        self.press("escape");
        row
    }
}

#[test]
fn a_newer_version_is_looked_for_at_the_start_and_once_a_day() {
    let updates = Arc::new(TestUpdates::default());
    let mut party = Party::start(two_songs(), None, room(&updates));
    party.wait_until(|_| updates.looks() == 1);
    party.cx.run_until_parked();
    let said = party.foot().said;
    assert_eq!(updates.looks(), 1);

    *updates.found.lock().unwrap() = Err(UpdateTrouble::NoList);
    party.cx.advance_clock(DAY);
    party.cx.run_until_parked();
    assert_eq!(updates.looks(), 2);
    let events = [Event::UpdateReady, Event::NoUpdate(UpdateTrouble::NoList)];
    assert_eq!(party.logged(), events);
    // Nobody hears about it, and the next day it tries again.
    assert_eq!(party.foot().said, said);
    party.cx.advance_clock(DAY);
    party.cx.run_until_parked();
    assert_eq!(updates.looks(), 3);
}

#[test]
fn it_is_installed_when_the_app_ends_and_never_during_a_song() {
    for closes_window in [false, true] {
        let updates = Arc::new(TestUpdates::default());
        let folder = two_songs();
        let font = folder.sound_font();
        let mut party = Party::start(folder, Some(font), room(&updates));
        party.add_folder();
        party.sing("Moon");
        party.wait_until(|_| updates.looks() == 1);
        party.play(ms(500));
        assert_eq!(updates.installed(), 0);
        assert_eq!(party.song_on().as_deref(), Some("Moon"));
        assert_eq!(open_speakers(&party.room), 1);
        end_app(party, closes_window);
        assert_eq!(updates.installed(), 1);
        // The updater comes last, so it never waits for a speaker.
        assert_eq!(updates.open_speakers.load(Ordering::Relaxed), 0);
    }
}

#[test]
fn an_update_leaves_the_summary_and_its_picture_alone() {
    let updates = Arc::new(TestUpdates::default());
    let folder = short_songs();
    let font = folder.sound_font();
    let mut party = Party::start(folder, Some(font), room(&updates));
    party.add_folder();
    party.wait_until(|_| updates.looks() == 1);
    party.sing_through("Sun");
    party.press(&key_for_it());
    let texts = party.summary().unwrap();
    assert!(!texts.is_empty());

    // A newer version comes while somebody chooses the place for the picture.
    party.press("enter");
    party.cx.advance_clock(DAY);
    party.wait_until(|_| updates.looks() == 2);
    assert_eq!(party.logged().last(), Some(&Event::UpdateReady));
    assert_eq!(updates.installed(), 0);
    assert_eq!(party.summary(), Some(texts));
    // Nothing on this page is about an update, so its key does nothing here.
    party.press(&command("u"));
    assert_eq!(party.opened_link(), None);

    let file = party.folder.0.join("night.png");
    party.put_picture(Some(file.clone()));
    party.wait_until(|party| party.was_saved().is_some());
    assert_eq!(party.was_saved(), Some(true));
    assert!(file.exists());
    assert_eq!(updates.installed(), 0);
}

#[test]
fn turned_off_it_never_looks_also_after_the_next_start() {
    let updates = Arc::new(TestUpdates::default());
    let mut party = Party::start(two_songs(), None, room(&updates));
    party.wait_until(|_| updates.looks() == 1);
    assert_eq!(party.row_of_updates(), words::UPDATES_ON.thai);
    party.select_setting(words::UPDATES_ON.thai);
    party.press("enter escape");
    assert_eq!(party.row_of_updates(), words::UPDATES_OFF.thai);
    assert!(!updates.is_on.load(Ordering::Relaxed));
    party.cx.advance_clock(DAY * 2);
    party.cx.run_until_parked();
    assert_eq!(updates.looks(), 1);

    drop_party(party, |folder| {
        let mut party = Party::start(folder, None, room(&updates));
        party.cx.run_until_parked();
        assert_eq!(party.row_of_updates(), words::UPDATES_OFF.thai);
        assert_eq!(updates.looks(), 1);
        // On again, it looks at once.
        party.select_setting(words::UPDATES_OFF.thai);
        party.press("enter");
        party.wait_until(|_| updates.looks() == 2);
        assert_eq!(party.kept(UPDATES).as_deref(), Some("on"));
    });
}

#[test]
fn an_app_that_cannot_update_itself_says_why_and_what_to_do() {
    let cases = [
        (
            NoUpdates::Misplaced,
            "ย้ายแอปไปที่ Applications",
            "to Applications",
        ),
        (NoUpdates::Fixed, "GitHub", "on GitHub"),
        (NoUpdates::Second, "ที่เปิดไว้ก่อน", "opened first"),
        (NoUpdates::Built, "สร้างเอง", "built this app"),
    ];
    for (why, thai, english) in cases {
        let room = Room {
            updates: Err(why),
            ..Room::default()
        };
        let mut party = Party::start(two_songs(), None, Arc::new(Mutex::new(room)));
        let row = party.row_of_updates();
        assert!(row.contains(thai), "{row}");
        assert!(
            words::updates(Err(why)).english.contains(english),
            "{why:?}"
        );
        // It is no switch, and what somebody chose before stays.
        party.select_setting(&row);
        party.press("enter escape");
        assert_eq!(party.row_of_updates(), row);
        assert_eq!(party.kept(UPDATES), None);
    }
}

/// Without its library the app does not know whether it may.
#[test]
fn a_second_qaraoke_does_not_look() {
    let folder = two_songs();
    let data = folder.0.join("data");
    let _party = Party::start(folder, None, Arc::default());
    let second = Folder::new();
    fs::remove_dir_all(&second.0).unwrap();
    let updates = Arc::new(TestUpdates::default());
    let mut second = Party::open(Folder(data.parent().unwrap().into()), None, room(&updates));
    second.wait_until(|party| party.foot().is_trouble);
    second.cx.advance_clock(DAY);
    second.cx.run_until_parked();
    assert_eq!(updates.looks(), 0);
}

#[test]
fn another_version_says_once_what_is_new_and_a_key_opens_the_rest() {
    let new = words::updated(VERSION).thai;
    let party = Party::new(two_songs());
    drop_party(party, |folder| {
        let mut party = Party::start(folder, None, Arc::default());
        assert_eq!(party.foot().said, None, "the same version");
        assert_eq!(party.kept(LAST_VERSION).as_deref(), Some(VERSION));
        party.keep(LAST_VERSION, "0.0.1");
        drop_party(party, |folder| {
            folder.add_song("Star", "", 1000);
            let mut party = Party::start(folder, None, Arc::default());
            // Not even the songs that came meanwhile take its place.
            party.wait_until(|party| party.notice().is_some());
            assert_eq!(party.foot().said.as_ref(), Some(&new));
            assert!(!party.foot().is_trouble);
            // Held down, it would open one page after the other.
            party.cx.simulate_event(KeyDownEvent {
                keystroke: key(&command("u")),
                is_held: true,
                prefer_character_input: false,
            });
            assert_eq!(party.opened_link(), None);
            party.press(&command("u"));
            let page = format!("https://github.com/fourbite/qaraoke/releases/tag/v{VERSION}");
            assert_eq!(party.opened_link(), Some(page));
            party.cx.simulate_input("M");
            assert_ne!(party.foot().said.as_ref(), Some(&new));

            drop_party(party, |folder| {
                let mut party = Party::start(folder, None, Arc::default());
                assert_ne!(party.foot().said, Some(new));
            });
        });
    });
}

#[test]
fn the_first_start_has_nothing_new_but_one_after_version_0_1_has() {
    let mut party = Party::start(two_songs(), None, Arc::default());
    assert_ne!(party.foot().said, Some(words::updated(VERSION).thai));
    // Version 0.1 had folders, and did not keep which version it was.
    party.add_folder();
    drop_party(party, |folder| {
        let library = rusqlite::Connection::open(folder.0.join("data/library.db")).unwrap();
        let forget = "DELETE FROM settings WHERE name = 'version'";
        assert_eq!(library.execute(forget, []).unwrap(), 1);
        drop(library);
        let mut party = Party::start(folder, None, Arc::default());
        assert_eq!(party.foot().said, Some(words::updated(VERSION).thai));
    });
}

#[test]
fn the_line_and_its_key_are_drawn_and_can_be_clicked() {
    let (mut party, mut screen) = drawn_party(two_songs());
    party.add_folder();
    party.use_sound_font();
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        let picker = window.read(cx).picker.clone();
        picker.update(cx, Picker::tell_update);
    });
    let shown = picture(&mut party, &mut screen);
    let key = party.cx.debug_bounds("news").unwrap();
    assert!(shown.count(key, TEXT) > 0 && shown.count(key, MUTED) > 0);
    party.cx.simulate_click(key.center(), Modifiers::default());
    assert!(party.opened_link().is_some());
}
