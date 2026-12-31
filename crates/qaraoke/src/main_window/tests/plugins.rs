//! Songs that a plugin reads, in the whole app.

use super::*;
use crate::{
    host::NotOn,
    log::Event,
    made_plugin as made,
    reader::{Fault, Unread},
};

/// Turns the song into one that only the plugin reads.
fn give_to_plugin(folder: &Folder, title: &str) -> PathBuf {
    let song = folder.songs().join(title).with_extension("kar");
    let bytes = fs::read(&song).unwrap();
    fs::remove_file(&song).unwrap();
    let song = song.with_extension("abc");
    fs::write(&song, [b"k", &*bytes].concat()).unwrap();
    song
}

fn plugin(version: &str) -> Vec<u8> {
    made::plugin(version, "abc", &[])
}

impl Party {
    fn try_plugin(&mut self, file: Vec<u8>) -> Result<String, NotOn> {
        let window = self.window.clone();
        let added = self.cx.update(|_, cx| {
            let host = window.read(cx).host.clone();
            host.update(cx, |host, cx| host.turn_on_plugin(file, Vec::new(), cx))
        });
        let done = Rc::new(std::cell::RefCell::new(None));
        let result = done.clone();
        self.cx
            .update(|_, cx| cx.spawn(async move |_| *result.borrow_mut() = Some(added.await)))
            .detach();
        self.wait_until(|_| done.borrow().is_some());
        done.take().unwrap()
    }

    fn turn_on(&mut self, file: Vec<u8>) -> String {
        self.try_plugin(file).unwrap()
    }

    fn turn_off(&mut self, hash: &str) {
        let window = self.window.clone();
        self.cx.update(|_, cx| {
            let host = window.read(cx).host.clone();
            host.update(cx, |host, cx| host.set_reader(hash, false, cx));
        });
    }

    /// Until the song can be sung, or cannot.
    fn wait_for_song(&mut self, song: &Path, is_available: bool) {
        let window = self.window.clone();
        self.wait_until(|party| {
            party.cx.read(|cx| {
                let song = window.read(cx).host.read(cx).song(song);
                song.is_some_and(|song| song.is_available) == is_available
            })
        });
    }
}

/// Ends the app and starts it again with the same data.
fn again(party: Party) -> Party {
    let mut next = None;
    drop_party(party, |folder| {
        let sound_font = folder.sound_font();
        next = Some(Party::start(folder, Some(sound_font), Arc::default()));
    });
    next.unwrap()
}

#[test]
fn a_song_of_a_plugin_is_a_song_like_every_other() {
    let folder = two_songs();
    let moon = give_to_plugin(&folder, "Moon");
    let mut party = Party::new(folder);
    assert_eq!(party.titles(), ["Sun"]);
    party.turn_on(plugin("1"));
    party.wait_for_song(&moon, true);
    party.wait_until(|party| party.titles() == ["Moon", "Sun"]);
    party.sing("Moon");
    assert!(party.is_on_stage());
}

#[test]
fn a_song_waits_for_its_plugin_with_all_that_is_kept_for_it() {
    let folder = two_songs();
    let moon = give_to_plugin(&folder, "Moon");
    let mut party = Party::new(folder);
    let hash = party.turn_on(plugin("1"));
    party.wait_for_song(&moon, true);
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        let host = window.read(cx).host.clone();
        host.update(cx, |host, cx| {
            host.toggle_favourite(&moon, cx);
            let library = host.library_mut().unwrap();
            library.add_sung(&moon, None, 100);
            library.edit_queue(|queue| queue.add(&moon));
        });
    });
    party.turn_off(&hash);
    party.wait_for_song(&moon, false);

    // The queue goes past it, and it keeps its place.
    party.press("escape escape escape");
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        let host = window.read(cx).host.clone();
        host.update(cx, |host, cx| host.sing_next(cx));
    });
    let off = Event::Trouble(Trouble::Song(Unread::Plugin(Fault::Off)));
    party.wait_until(|party| party.logged().contains(&off));
    assert_eq!(party.queue(), ["Moon"]);

    // It is off after the next start too, and on after the one that follows when somebody turns it on.
    let mut party = again(party);
    party.cx.run_until_parked();
    party.wait_for_song(&moon, false);
    assert_eq!(party.queue(), ["Moon"]);
    assert_eq!(party.turn_on(plugin("1")), hash);
    party.wait_for_song(&moon, true);
    let mut party = again(party);
    party.wait_for_song(&moon, true);
    let window = party.window.clone();
    party.cx.read(|cx| {
        let host = window.read(cx).host.read(cx);
        assert!(host.is_favourite(&moon) && host.has_history());
    });
    assert_eq!(party.queue(), ["Moon"]);
}

#[test]
fn another_version_takes_over_and_gives_back() {
    let folder = two_songs();
    let moon = give_to_plugin(&folder, "Moon");
    let mut party = Party::new(folder);
    let old = party.turn_on(plugin("1"));
    party.wait_for_song(&moon, true);
    let new = party.turn_on(plugin("2"));
    assert_ne!(old, new);
    let both = format!("{old} {new}");
    for (hash, on) in [(&new, &both), (&old, &old)] {
        party.wait_for_song(&moon, true);
        let window = party.window.clone();
        party.cx.read(|cx| {
            let on_next_time = window.read(cx).host.read(cx).setting("readers");
            assert_eq!(on_next_time, Some(on.as_str()));
        });
        party.turn_off(hash);
    }
    party.wait_for_song(&moon, false);
}

#[test]
fn what_is_no_plugin_changes_nothing() {
    let mut party = Party::new(two_songs());
    let refused = party.try_plugin(b"no plugin".to_vec()).unwrap_err();
    assert_eq!(
        refused,
        NotOn::Refused(qaraoke_plugins::Refusal::NotWebAssembly)
    );
    let copies = party.folder.0.join("data/plugins");
    assert!(!copies.exists());
    // Without room for the copy it would be gone after the next start.
    fs::write(&copies, "a file in its place").unwrap();
    let not_saved = party.try_plugin(plugin("1"));
    assert!(matches!(not_saved, Err(NotOn::NotSaved(_))));
    let window = party.window.clone();
    party.cx.read(|cx| {
        let host = window.read(cx).host.read(cx);
        assert_eq!(host.setting("readers"), None);
    });
}

#[test]
fn without_a_library_no_plugin_is_turned_on() {
    let folder = two_songs();
    // A file is where the folder of the library should be.
    fs::write(folder.0.join("data"), "").unwrap();
    let mut party = Party::open(folder, None, Arc::default());
    assert_eq!(party.try_plugin(plugin("1")), Err(NotOn::NoLibrary));
}

#[test]
fn a_plugin_without_its_right_copy_is_not_turned_on_and_its_songs_wait() {
    let folder = two_songs();
    let moon = give_to_plugin(&folder, "Moon");
    let mut party = Party::new(folder);
    let hash = party.turn_on(plugin("1"));
    party.wait_for_song(&moon, true);
    let copy = party.folder.0.join("data/plugins").join(&hash);
    let copy = copy.with_extension("wasm");
    let good = fs::read(&copy).unwrap();
    fs::write(&copy, plugin("2")).unwrap();
    let mut party = again(party);
    party.wait_for_song(&moon, false);
    fs::remove_file(&copy).unwrap();
    let mut party = again(party);
    party.wait_for_song(&moon, false);
    // The right one is back.
    fs::write(&copy, good).unwrap();
    let mut party = again(party);
    party.wait_for_song(&moon, true);
}

#[test]
fn a_backup_leaves_the_plugins_as_they_are() {
    let folder = two_songs();
    let moon = give_to_plugin(&folder, "Moon");
    let mut party = Party::new(folder);
    let hash = party.turn_on(plugin("1"));
    party.wait_for_song(&moon, true);
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        let host = window.read(cx).host.clone();
        host.update(cx, |host, cx| {
            let backup = host.back_up().unwrap().wait(|_| true).unwrap();
            assert!(host.bring_back(backup, cx));
            // It is closed just now.
            host.set_reader(&hash, false, cx);
        });
    });
    party.wait_until(Party::has_library);
    party.wait_for_song(&moon, false);
    let mut party = again(party);
    party.wait_until(Party::has_library);
    // The song says nothing yet: it was out of reach when the app ended.
    let window = party.window.clone();
    party.cx.read(|cx| {
        let on = window.read(cx).host.read(cx).setting("readers");
        assert_eq!(on, Some(""));
    });
}
