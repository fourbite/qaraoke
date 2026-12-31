//! A microphone that is made up: what it hears, when it is open, and when somebody is asked about it.

use async_channel::{Receiver, Sender};
use qaraoke_engine::{Ear, Heard, InputError, listen};

use super::{
    new_year::{eve, room_at},
    summary::key_for_it,
    *,
};
use crate::{
    microphone::Deaf,
    microphones::{Listener, Microphones, Permission},
};

/// The microphones of the room.
pub(super) struct Desk {
    /// The names of the ones that are connected, which are their ids too.
    devices: Vec<&'static str>,
    permission: Permission,
    /// The questions to the user that have no answer yet.
    questions: Vec<Sender<bool>>,
    /// How many times one was opened, and which.
    opened: Vec<String>,
    /// How many times the app tried to open one.
    tries: usize,
    /// How many of them began to listen.
    started: usize,
    /// How many are open now.
    open: usize,
    /// How many were still open when the app had ended. After that a test closes all that is left, and a real app
    /// does not.
    left_open: Option<usize>,
    /// The one that listens.
    ear: Option<Ear>,
    /// What somebody sings: the size of each sample.
    voice: f32,
    /// Or a steady note with this frequency in the place of that.
    pub(super) tone: Option<f32>,
    pub(super) is_lost: bool,
    /// The system says no only when one is opened, as on Windows.
    refuses: bool,
}

impl Default for Desk {
    fn default() -> Self {
        Self {
            devices: Vec::new(),
            permission: Permission::Given,
            questions: Vec::new(),
            opened: Vec::new(),
            tries: 0,
            started: 0,
            open: 0,
            left_open: None,
            ear: None,
            voice: 0.,
            tone: None,
            is_lost: false,
            refuses: false,
        }
    }
}

impl Desk {
    /// The app has ended just now.
    pub(super) fn note_the_end(&mut self) {
        self.left_open = Some(self.open);
    }

    /// Sings for 10 ms.
    pub(super) fn speak(&mut self, now: Duration) {
        if let Some(ear) = self.ear.as_mut().filter(|_| self.started > 0) {
            let noise = |i: u32| {
                if i.is_multiple_of(2) {
                    self.voice
                } else {
                    -self.voice
                }
            };
            let sing = |i: u32, tone: f32| {
                let second = now.as_secs_f64() + f64::from(i) / f64::from(RATE);
                let turn = (second * f64::from(tone)).fract() as f32;
                (turn * std::f32::consts::TAU).sin() * 0.2
            };
            let sample = |i| self.tone.map_or_else(|| noise(i), |tone| sing(i, tone));
            let samples: Vec<f32> = (0..RATE / 100).map(sample).collect();
            ear.take(&samples, 1, now);
        }
    }
}

pub(super) struct TestMicrophones(pub Arc<Mutex<Room>>);

struct TestListener(Arc<Mutex<Room>>);

impl Listener for TestListener {
    fn start(&self) -> Result<(), InputError> {
        self.0.lock().unwrap().microphones.started += 1;
        Ok(())
    }

    fn is_lost(&self) -> bool {
        self.0.lock().unwrap().microphones.is_lost
    }
}

impl Drop for TestListener {
    fn drop(&mut self) {
        let mut room = self.0.lock().unwrap();
        room.microphones.open -= 1;
        room.microphones.ear = None;
    }
}

impl Microphones for TestMicrophones {
    fn list(&self) -> Vec<SoundDevice> {
        let room = self.0.lock().unwrap();
        let devices = room.microphones.devices.iter();
        devices.map(|name| device(name)).collect()
    }

    fn permission(&self) -> Permission {
        self.0.lock().unwrap().microphones.permission
    }

    fn ask(&self) -> Receiver<bool> {
        let (answer, answered) = async_channel::bounded(1);
        self.0.lock().unwrap().microphones.questions.push(answer);
        answered
    }

    fn open(&self, id: &str) -> Result<(Box<dyn Listener>, Heard), InputError> {
        let mut room = self.0.lock().unwrap();
        let desk = &mut room.microphones;
        desk.tries += 1;
        if desk.refuses {
            return Err(InputError::Refused);
        }
        if !desk.devices.contains(&id) {
            return Err(InputError::Away);
        }
        let (ear, heard) = listen(RATE);
        desk.opened.push(id.to_owned());
        (desk.ear, desk.is_lost) = (Some(ear), false);
        desk.open += 1;
        assert_eq!(desk.open, 1, "one at a time");
        Ok((Box::new(TestListener(self.0.clone())), heard))
    }
}

/// A room with these microphones.
pub(super) fn room(permission: Permission) -> Arc<Mutex<Room>> {
    let microphones = Desk {
        devices: vec!["Mic", "Headset"],
        permission,
        ..Desk::default()
    };
    Arc::new(Mutex::new(Room {
        microphones,
        ..Room::default()
    }))
}

pub(super) fn party_in(folder: Folder, room: Arc<Mutex<Room>>) -> Party {
    let sound_font = folder.sound_font();
    let mut party = Party::start(folder, Some(sound_font), room);
    party.add_folder();
    party
}

/// A party that uses the microphone called Mic, back at the picker.
pub(super) fn party_with_microphone(folder: Folder) -> Party {
    let mut party = party_in(folder, room(Permission::Given));
    party.choose_microphone("Mic");
    party.press("escape");
    party
}

impl Party {
    pub(super) fn desk<T>(&self, use_it: impl FnOnce(&mut Desk) -> T) -> T {
        use_it(&mut self.room.lock().unwrap().microphones)
    }

    pub(super) fn choose_microphone(&mut self, name: &str) {
        self.select_microphone(name);
        self.press("enter");
        self.cx.run_until_parked();
    }

    /// Fails at once when the row is not there.
    fn select_microphone(&mut self, name: &str) {
        if self.settings().is_none() {
            self.press(&command(","));
        }
        self.cx.run_until_parked();
        let rows = self.microphone_rows();
        assert!(rows.iter().any(|row| row == name), "{name} in {rows:?}");
        self.select_setting(name);
    }

    /// The rows of the microphones.
    fn microphone_rows(&mut self) -> Vec<String> {
        let rows = self.rows();
        let is_none = |row: &String| row.trim_start_matches("* ") == words::NO_MICROPHONE.thai;
        let first = rows.iter().position(is_none).expect("a row for none");
        // Between them and the volume is the row of the score.
        let end = rows.iter().position(|row| row == "100%").unwrap() - 1;
        rows[first..end].to_vec()
    }

    fn microphone<T>(&mut self, read: impl FnOnce(&Microphone) -> T) -> T {
        let window = self.window.clone();
        self.cx.read(|cx| read(window.read(cx).microphone.read(cx)))
    }

    /// Whether one is open. What the app shows is always the same.
    fn listens(&mut self) -> bool {
        let is_open = self.desk(|desk| desk.open == 1);
        assert_eq!(self.microphone(Microphone::is_listening), is_open);
        self.cx.run_until_parked_with_frame();
        let is_in_sight = self.cx.debug_bounds("listening").is_some();
        assert_eq!(is_in_sight, is_open, "the sign on {:?}", self.keys());
        is_open
    }

    /// The song goes on, and nothing in the background has run yet.
    fn play_at_once(&mut self) {
        let player = self.player();
        self.cx
            .update(|_, cx| player.update(cx, |player, cx| player.play(cx)));
    }

    /// A choice without the settings, for a moment in which nothing else may run.
    fn choose_at_once(&mut self, id: Option<&str>) {
        let window = self.window.clone();
        let id = id.map(str::to_owned);
        self.cx.update(|_, cx| {
            let microphone = window.read(cx).microphone.clone();
            microphone.update(cx, |microphone, cx| microphone.choose(id, cx));
        });
    }

    fn deaf_text(&mut self) -> Option<String> {
        let page = self.settings()?;
        self.cx.read(|cx| page.read(cx).trouble_text(cx))
    }
}

#[test]
fn no_microphone_is_used_until_somebody_chooses_one() {
    let mut party = party_in(two_songs(), room(Permission::Open));
    party.sing("Moon");
    party.play(ms(3000));
    assert!(!party.listens());
    party.select_microphone("Mic");
    assert_eq!(party.microphone_rows(), ["* ไม่ใช้", "Mic", "Headset"]);
    party.play(ms(3000));
    assert_eq!(party.desk(|desk| desk.questions.len()), 0);
    assert_eq!(party.desk(|desk| desk.opened.len()), 0);
}

#[test]
fn nobody_listens_to_somebody_who_puts_words_on_music() {
    let mut party = party_with_microphone(taps::with_music(60_000));
    party.open_words();
    party.press("enter enter");
    party.play(ms(3000));
    assert!(party.is_music_on());
    assert!(!party.listens());
    assert_eq!(party.desk(|desk| desk.tries), 0);
}

#[test]
fn the_choice_asks_once_and_a_yes_is_kept() {
    let mut party = party_in(two_songs(), room(Permission::Open));
    party.sing("Moon");
    party.choose_microphone("Mic");
    party.play(ms(1000));
    assert_eq!(party.desk(|desk| desk.questions.len()), 1);
    assert_eq!(party.microphone_rows()[0], "* ไม่ใช้");
    assert_eq!(party.desk(|desk| desk.opened.len()), 0);

    party.desk(|desk| {
        desk.permission = Permission::Given;
        desk.questions[0].try_send(true).unwrap();
    });
    party.play(ms(500));
    assert_eq!(party.microphone_rows(), ["ไม่ใช้", "* Mic", "Headset"]);
    assert!(party.listens());
    assert_eq!(party.deaf_text(), None);
    drop_party(party, |folder| {
        let mut party = party_in(folder, room(Permission::Given));
        party.sing("Moon");
        party.play(ms(500));
        assert!(party.listens());
        assert_eq!(party.desk(|desk| desk.opened.clone()), ["Mic"]);
        assert_eq!(party.desk(|desk| desk.questions.len()), 0);
    });
}

#[test]
fn a_no_is_accepted_and_the_app_says_how_to_change_it() {
    let mut party = party_in(two_songs(), room(Permission::Open));
    party.sing("Moon");
    party.choose_microphone("Mic");
    party.desk(|desk| {
        desk.permission = Permission::Refused;
        desk.questions[0].try_send(false).unwrap();
    });
    party.play(ms(5000));
    let text = words::deaf(Deaf::Refused).thai;
    assert_eq!(party.deaf_text().as_deref(), Some(text));
    assert_eq!(party.microphone_rows()[0], "* ไม่ใช้");
    // The system would not ask again, and the answer is the same.
    party.choose_microphone("Headset");
    assert_eq!(party.deaf_text().as_deref(), Some(text));
    assert_eq!(party.microphone_rows()[0], "* ไม่ใช้");
    party.choose_microphone("* ไม่ใช้");
    assert_eq!(party.deaf_text(), None);
    assert_eq!(party.desk(|desk| desk.questions.len()), 1);
    assert_eq!(party.desk(|desk| desk.opened.len()), 0);
}

#[test]
fn a_yes_that_comes_after_another_choice_means_nothing() {
    let mut party = party_in(two_songs(), room(Permission::Open));
    party.sing("Moon");
    party.choose_microphone("Mic");
    party.choose_microphone("Headset");
    party.choose_microphone("* ไม่ใช้");
    party.desk(|desk| {
        desk.permission = Permission::Given;
        for question in &desk.questions {
            let _ = question.try_send(true);
        }
    });
    party.play(ms(3000));
    assert_eq!(party.microphone_rows()[0], "* ไม่ใช้");
    assert!(!party.listens());

    // The page may be closed by then, and the last choice counts.
    party.desk(|desk| desk.permission = Permission::Open);
    party.choose_microphone("Mic");
    party.choose_microphone("Headset");
    party.press("escape");
    party.desk(|desk| {
        desk.permission = Permission::Given;
        assert!(desk.questions[2].try_send(true).is_err());
        desk.questions[3].try_send(true).unwrap();
    });
    party.play(ms(500));
    assert_eq!(party.desk(|desk| desk.opened.clone()), ["Headset"]);
}

#[test]
fn a_choice_from_before_never_asks_by_itself() {
    let party = party_with_microphone(two_songs());
    drop_party(party, |folder| {
        let mut party = party_in(folder, room(Permission::Open));
        party.sing("Moon");
        party.play(ms(3000));
        assert_eq!(party.desk(|desk| desk.questions.len()), 0);
        assert_eq!(party.desk(|desk| desk.opened.len()), 0);
        party.select_microphone("* Mic");
        let text = words::deaf(Deaf::Forgotten).thai;
        assert_eq!(party.deaf_text().as_deref(), Some(text));
        party.press("enter");
        party.desk(|desk| {
            desk.permission = Permission::Given;
            desk.questions[0].try_send(true).unwrap();
        });
        party.play(ms(2500));
        assert!(party.listens());
        assert_eq!(party.deaf_text(), None);
    });
}

#[test]
fn it_listens_only_while_a_song_plays() {
    let mut party = party_with_microphone(two_songs());
    party.play(ms(3000));
    assert!(!party.listens());
    party.sing("Moon");
    party.play(ms(200));
    assert!(party.listens());
    party.press("escape");
    assert!(party.listens(), "on the picker too");
    party.press("escape escape");

    party.press("space");
    party.play(ms(200));
    assert!(!party.listens());
    party.press("space");
    party.play(ms(200));
    assert!(party.listens());
    // A pause that is over before the microphone is closed costs nothing.
    party.press("space space");
    party.play(ms(200));
    assert!(party.listens());

    party.select_setting("ตามเสียง");
    party.press("enter");
    party.play(ms(200));
    assert!(!party.listens());
    party.press("enter");
    party.play(ms(200));
    assert!(party.listens());
    party.press("escape");

    // In the break after it, nobody sings.
    party.end_song_before(&["Moon"]);
    party.play(ms(200));
    assert!(party.sees_break());
    assert!(!party.listens());
    party.press(&command("right"));
    party.wait_for("Moon");
    party.play(ms(200));
    assert!(party.listens());
    party.press(&command("right"));
    party.play(ms(200));
    assert!(!party.listens());
}

#[test]
fn it_is_closed_during_the_countdown() {
    let mut party = party_with_microphone(two_songs());
    party.set_time(eve("23:59:45"));
    party.sing("Moon");
    party.play(ms(200));
    assert!(party.listens());
    party.set_time(eve("23:59:50"));
    party.play(ms(200));
    assert_eq!(party.desk(|desk| desk.open), 0);
}

#[test]
fn it_never_starts_when_the_song_ends_while_it_opens() {
    let mut party = party_with_microphone(two_songs());
    party.sing("Moon");
    party.press("space");
    party.play(ms(200));
    let (opened, started) = party.desk(|desk| (desk.opened.len(), desk.started));
    party.play_at_once();
    // One step after the other, until it is open.
    while party.desk(|desk| desk.opened.len()) == opened {
        assert!(party.cx.tick(), "it never opens");
    }
    assert_eq!(party.desk(|desk| desk.started), started);
    let player = party.player();
    party
        .cx
        .update(|_, cx| player.update(cx, |player, cx| player.stop(cx)));
    party.play(ms(500));
    assert_eq!(party.desk(|desk| (desk.open, desk.started)), (0, started));
}

/// Between the moment that the sign is there and the one in which the thread for the sound begins.
#[test]
fn it_never_starts_when_it_has_to_stop_just_before() {
    let pause = |party: &mut Party| party.press("space");
    let use_none = |party: &mut Party| party.choose_at_once(None);
    let stops: [&dyn Fn(&mut Party); 2] = [&pause, &use_none];
    for stop in stops {
        let mut party = party_with_microphone(two_songs());
        party.sing("Moon");
        party.press("space");
        party.play(ms(200));
        let started = party.desk(|desk| desk.started);
        party.play_at_once();
        while !party.microphone(Microphone::is_listening) {
            assert!(party.cx.tick(), "it never opens");
        }
        assert_eq!(party.desk(|desk| (desk.open, desk.started)), (1, started));
        stop(&mut party);
        party.play(ms(500));
        assert_eq!(party.desk(|desk| (desk.open, desk.started)), (0, started));
    }
}

#[test]
fn no_microphone_is_left_open_when_the_app_ends() {
    fn is_about_to_open(party: &mut Party) {
        party.play_at_once();
    }
    fn is_open_and_nobody_knows_it_yet(party: &mut Party) {
        party.play_at_once();
        while party.desk(|desk| desk.open) == 0 {
            assert!(party.cx.tick(), "it never opens");
        }
        assert!(!party.microphone(Microphone::is_listening));
    }
    fn is_not_wanted_any_more(party: &mut Party) {
        is_open_and_nobody_knows_it_yet(party);
        party.choose_at_once(None);
    }
    fn is_about_to_listen(party: &mut Party) {
        let started = party.desk(|desk| desk.started);
        party.play_at_once();
        while !party.microphone(Microphone::is_listening) {
            assert!(party.cx.tick(), "it never opens");
        }
        assert_eq!(party.desk(|desk| (desk.open, desk.started)), (1, started));
    }
    fn listens(party: &mut Party) {
        party.play_at_once();
        party.play(ms(200));
        assert!(party.listens());
    }
    let moments = [
        is_about_to_open,
        is_open_and_nobody_knows_it_yet,
        is_not_wanted_any_more,
        is_about_to_listen,
        listens,
    ];
    for (number, moment) in moments.into_iter().enumerate() {
        for closes_window in [false, true] {
            let mut party = party_with_microphone(two_songs());
            party.sing("Moon");
            party.press("space");
            party.play(ms(200));
            moment(&mut party);
            let room = party.room.clone();
            end_app(party, closes_window);
            let left_open = room.lock().unwrap().microphones.left_open;
            assert_eq!(left_open, Some(0), "{number}, {closes_window}");
        }
    }
}

/// The tests have one thread for all that runs in the background, so a microphone that hangs would stop them. This
/// is what the app knows of one.
#[test]
fn a_microphone_that_never_closes_does_not_keep_the_app_open() {
    for closes_window in [false, true] {
        let mut party = party_with_microphone(two_songs());
        party.sing("Moon");
        party.play(ms(200));
        assert!(party.listens());
        party.press("escape");
        party.add_to_queue(&["Sun"]);
        let hold = party.microphone(Microphone::hold_open);
        assert!(hold.is_some());
        let (folder, waited) = time_the_end(party, closes_window);
        drop(hold);
        assert!(waited >= ms(9000), "nobody waited for it: {waited:?}");
        assert!(waited < ms(15_000), "it waited for too long: {waited:?}");
        // The library was saved before that.
        let queue = Party::new(folder).queue();
        assert_eq!(queue.last().map(String::as_str), Some("Sun"));
    }
}

#[test]
fn another_choice_takes_over_during_a_song_and_none_ends_it() {
    let mut party = party_with_microphone(two_songs());
    party.sing("Moon");
    party.play(ms(200));
    party.choose_microphone("Headset");
    party.play(ms(200));
    assert!(party.listens());
    assert_eq!(party.desk(|desk| desk.opened.clone()), ["Mic", "Headset"]);
    // The same one again changes nothing.
    party.choose_microphone("* Headset");
    party.play(ms(3000));
    assert_eq!(party.desk(|desk| desk.opened.len()), 2);
    party.choose_microphone("ไม่ใช้");
    party.play(ms(200));
    assert!(!party.listens());
}

#[test]
fn a_microphone_that_goes_away_never_stops_the_song_and_is_used_again() {
    let mut party = party_with_microphone(two_songs());
    party.sing("Moon");
    party.play(ms(1000));
    let position = party.position();
    party.desk(|desk| (desk.devices, desk.is_lost) = (vec!["Headset"], true));
    party.play(ms(5000));
    // Once at the start, and then every 2 seconds.
    assert_eq!(party.desk(|desk| desk.tries), 3);
    assert!(!party.listens());
    assert_eq!(party.position(), position + ms(5000));
    // The other one is there, but nobody chose it.
    assert_eq!(party.desk(|desk| desk.opened.clone()), ["Mic"]);
    party.press(&command(","));
    party.wait_until(|party| party.microphone_rows().len() == 3);
    let away = format!("* {}", words::MICROPHONE_AWAY.thai);
    assert_eq!(party.microphone_rows(), ["ไม่ใช้", "Headset", &away]);

    party.desk(|desk| desk.devices = vec!["Mic", "Headset"]);
    let position = party.position();
    party.play(ms(2500));
    assert!(party.listens());
    assert_eq!(party.position(), position + ms(2500));
    assert_eq!(party.stage_trouble(), None);
}

#[test]
fn a_microphone_that_comes_while_the_page_is_open_has_a_row() {
    let mut party = party_in(two_songs(), room(Permission::Given));
    party.press(&command(","));
    party.cx.run_until_parked();
    assert_eq!(party.microphone_rows(), ["* ไม่ใช้", "Mic", "Headset"]);
    party.desk(|desk| desk.devices.push("Third"));
    party.play(ms(2500));
    assert_eq!(party.microphone_rows()[3..], ["Third"]);
}

#[test]
fn the_page_says_when_it_listens_on_the_rows_of_the_microphones() {
    let mut party = party_with_microphone(two_songs());
    let about = |party: &mut Party, row| {
        party.select_microphone(row);
        let page = party.settings().unwrap();
        party.cx.read(|cx| page.read(cx).about_selected(cx))
    };
    let text = Some(words::WHEN_IT_LISTENS.thai);
    assert_eq!(about(&mut party, "ไม่ใช้").as_deref(), text);
    assert_eq!(about(&mut party, "* Mic").as_deref(), text);
    party.press("down down down");
    let page = party.settings().unwrap();
    assert_eq!(party.selected_setting().as_deref(), Some("100%"));
    assert_eq!(party.cx.read(|cx| page.read(cx).about_selected(cx)), None);
}

#[test]
fn a_permission_that_was_taken_back_is_told_and_nothing_opens() {
    let mut party = party_with_microphone(two_songs());
    party.desk(|desk| desk.permission = Permission::Refused);
    party.sing("Moon");
    party.play(ms(3000));
    assert_eq!(party.desk(|desk| desk.opened.len()), 0);
    party.select_microphone("* Mic");
    let text = words::deaf(Deaf::Refused).thai;
    assert_eq!(party.deaf_text().as_deref(), Some(text));
}

#[test]
fn windows_says_no_when_it_opens() {
    let mut party = party_with_microphone(two_songs());
    party.desk(|desk| desk.refuses = true);
    party.sing("Moon");
    party.play(ms(500));
    party.press(&command(","));
    let text = words::deaf(Deaf::Refused).thai;
    assert_eq!(party.deaf_text().as_deref(), Some(text));
    // Somebody allows it.
    party.desk(|desk| desk.refuses = false);
    party.play(ms(2500));
    assert!(party.listens());
    assert_eq!(party.deaf_text(), None);
}

/// A party whose app has just tried to open Mic, and does not know yet how that ended.
fn party_in_a_try(prepare: impl FnOnce(&mut Desk)) -> Party {
    let mut party = party_with_microphone(two_songs());
    party.sing("Moon");
    party.press("space");
    party.play(ms(200));
    party.desk(prepare);
    let tries = party.desk(|desk| desk.tries);
    party.play_at_once();
    while party.desk(|desk| desk.tries) == tries {
        assert!(party.cx.tick(), "it never tries");
    }
    party
}

/// The answer to a try is about the microphone of that try.
#[test]
fn a_no_that_comes_after_another_choice_means_nothing() {
    let mut party = party_in_a_try(|desk| desk.refuses = true);
    party.choose_at_once(None);
    party.play(ms(3000));
    assert_eq!(party.microphone(Microphone::deaf), None);
}

#[test]
fn a_try_that_ends_late_does_not_take_away_what_the_last_choice_said() {
    let mut party = party_in_a_try(|desk| desk.devices.clear());
    party.choose_at_once(None);
    party.desk(|desk| desk.permission = Permission::Refused);
    party.choose_at_once(Some("Headset"));
    party.play(ms(3000));
    assert_eq!(party.microphone(Microphone::deaf), Some(Deaf::Refused));
}

/// The microphone of a wireless headset turns its speaker into another one.
#[test]
fn a_speaker_that_changes_does_not_close_the_microphone_and_one_that_is_gone_does() {
    let mut party = party_with_microphone(two_songs());
    party.sing("Moon");
    party.play(ms(500));
    party.lose_speaker();
    party.plug_in();
    party.play(ms(1000));
    assert!(party.listens());
    assert_eq!(party.desk(|desk| desk.opened.len()), 1);

    party.unplug();
    party.play(ms(4500));
    assert!(party.listens());
    party.play(ms(1000));
    assert!(!party.listens());
    party.plug_in();
    party.play(ms(1500));
    assert!(party.listens());
}

#[test]
fn the_level_moves_with_the_voice() {
    let mut party = party_with_microphone(two_songs());
    party.sing("Moon");
    party.select_microphone("* Mic");
    let width = |party: &mut Party, voice| {
        party.desk(|desk| desk.voice = voice);
        party.play(ms(200));
        party.cx.run_until_parked_with_frame();
        party.cx.debug_bounds("level").unwrap().size.width / px(1.)
    };
    let loud = width(&mut party, 1.);
    let place = party.rows().iter().position(|row| row == "* Mic").unwrap();
    let row: &'static str = format!("setting {place}").leak();
    let row = party.cx.debug_bounds(row).unwrap();
    let level = party.cx.debug_bounds("level").unwrap();
    assert!(row.contains(&level.center()), "{level:?} in {row:?}");
    assert!(loud > 50., "{loud}");
    let half = width(&mut party, 0.0316);
    assert!((half / loud - 0.5).abs() < 0.02, "{half} of {loud}");
    assert_eq!(width(&mut party, 0.), 0.);

    party.press("escape space");
    party.play(ms(200));
    party.press(&command(","));
    party.cx.run_until_parked_with_frame();
    assert!(party.cx.debug_bounds("level").is_none());
}

/// The files below a folder with what is in them.
fn files(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files(&path));
        } else {
            let bytes = fs::read(&path).unwrap();
            found.push((path, bytes));
        }
    }
    found.sort();
    found
}

/// There is no new file, and none has the samples. What is in the library differs by itself, because the choice and
/// the times are there.
#[test]
fn the_voice_is_in_no_file_and_not_in_the_speaker() {
    // No other number has these bytes.
    const VOICE: f32 = 0.734_512_3;
    let night = |has_microphone: bool| {
        let mut party = if has_microphone {
            party_with_microphone(two_songs())
        } else {
            party_in(two_songs(), room(Permission::Given))
        };
        party.desk(|desk| desk.voice = VOICE);
        party.sing("Moon");
        let played = party.listen(ms(3000));
        assert_eq!(party.listens(), has_microphone);
        if has_microphone {
            assert!(party.microphone(Microphone::level).unwrap() > 0.9);
        }
        let mut names = Vec::new();
        drop_party(party, |folder| {
            for (path, bytes) in files(&folder.0) {
                for voice in [VOICE, -VOICE] {
                    let has_voice = bytes.windows(4).any(|it| it == voice.to_le_bytes());
                    assert!(!has_voice, "{path:?}");
                }
                names.push(path.strip_prefix(&folder.0).unwrap().to_owned());
            }
        });
        (names, played)
    };
    let (with, without) = (night(true), night(false));
    assert!(with.0.len() > 3);
    assert_eq!(with.0, without.0);
    assert!(with.1.iter().any(|sample| *sample != 0.));
    assert!(with.1 == without.1, "the speaker plays something else");
}

/// The pages that can be open while a song plays, each from the stage.
fn pages() -> [(Keys, String); 7] {
    let picker = |key: &str| format!("escape {key}");
    [
        (Keys::Stage, String::new()),
        (Keys::Song, command("i")),
        (Keys::Settings, command(",")),
        (Keys::Report, command("r")),
        (Keys::Picker, "escape".to_owned()),
        (Keys::Picker, picker(&command("e"))),
        (Keys::Summary, picker(&key_for_it())),
    ]
}

#[test]
fn the_sign_is_on_every_page_while_it_listens() {
    let mut party = party_with_microphone(two_songs());
    for (page, way) in pages() {
        party.sing("Moon");
        party.press(&way);
        party.play(ms(200));
        assert_eq!(party.keys(), page);
        assert!(party.listens(), "on {page:?}");
    }
}

#[test]
fn the_sign_is_in_both_windows() {
    let mut party = party_with_microphone(two_songs());
    party.move_to_tv();
    assert_eq!(party.sees("listening"), [false; 2]);
    party.sing("Moon");
    party.play(ms(200));
    assert_eq!(party.sees("listening"), [true; 2]);
    party.press(&command(","));
    party.play(ms(200));
    assert_eq!(party.sees("listening"), [true; 2]);
    party.choose_microphone("ไม่ใช้");
    party.play(ms(200));
    assert_eq!(party.sees("listening"), [false; 2]);
}

/// What every screen leaves free in a window of this size, from the top of the screen.
fn free_corner(window: Size<Pixels>) -> Bounds<Pixels> {
    let width = countdown::corner(window);
    Bounds::new(
        gpui::point(window.width - width, px(0.)),
        size(width, window.height * 0.12),
    )
}

/// The small time of the new year is in the same corner.
#[test]
fn the_sign_is_a_dot_and_a_word_and_only_the_dot_next_to_the_small_time() {
    let room = room_at(eve("20:00:00"));
    room.lock().unwrap().microphones.devices = vec!["Mic"];
    let (mut party, mut screen) = drawn_party_in(two_songs(), room);
    party.use_sound_font();
    party.add_folder();
    party.choose_microphone("Mic");
    let window = size(px(960.), px(600.));
    let corner = free_corner(window);
    for (page, way) in pages() {
        party.sing("Moon");
        party.press(&way);
        for (time, has_time) in [("20:00:00", false), ("23:57:00", true)] {
            party.set_time(eve(time));
            party.play(ms(200));
            let shown = picture(&mut party, &mut screen);
            let sign = party.cx.debug_bounds("listening").unwrap();
            assert_eq!(sign.intersect(&corner), sign, "{page:?}");
            // On the line of the time, which is 0.045 of the window high and begins half of that below the top.
            let middle = window.height * 0.045 * 1.25;
            assert!((sign.center().y - middle).abs() < px(1.), "{sign:?}");
            let dot = party.cx.debug_bounds("listening dot").unwrap();
            assert!(shown.count(dot, ACCENT) > 50, "none on {page:?}");
            assert!((dot.center().y - middle).abs() < px(1.), "{dot:?}");
            let word = party.cx.debug_bounds("listening word");
            assert_eq!(word.is_none(), has_time, "{page:?}");
            // Nothing else is there, and the time is to the right of it.
            assert_eq!(shown.count(corner, MUTED), 0);
            assert_eq!(shown.count(corner, TEXT), shown.count(sign, TEXT));
            assert_eq!(shown.count(sign, TEXT) > 50, !has_time);
            assert_eq!(shown.count(sign, ACCENT), shown.count(dot, ACCENT));
            let left = Bounds::from_corners(corner.origin, sign.bottom_left());
            assert_eq!(shown.count(left, ACCENT), 0);
            let others = shown.count(corner, ACCENT) - shown.count(dot, ACCENT);
            assert_eq!(others > 100, has_time);
            assert!(has_time || others == 0, "{others} on {page:?}");
        }
    }
    party.sing("Moon");
    party.press("space");
    party.play(ms(200));
    let shown = picture(&mut party, &mut screen);
    // The time is still there.
    assert_eq!(shown.count(corner, TEXT), 0);
    assert!(party.cx.debug_bounds("listening dot").is_none());
}

#[test]
fn the_word_is_there_only_where_it_fits_into_the_corner() {
    let room = room(Permission::Given);
    let (mut party, _screen) = drawn_party_in(two_songs(), room);
    party.use_sound_font();
    party.add_folder();
    party.choose_microphone("Mic");
    party.sing("Moon");
    party.play(ms(200));
    let mut look = |language: Language, height: f32, scale: f32, bar: f32| {
        party.cx.update(|_, cx| language.show(cx));
        let window = party.cx.platform_window();
        window.simulate_scale_factor_change(scale);
        if bar > 0. {
            party.draw_title_bar();
        }
        party.cx.simulate_resize(size(px(960.), px(height)));
        party.cx.run_until_parked_with_frame();
        let mut corner = free_corner(size(px(960.), px(height - bar)));
        corner.origin.y += px(bar);
        let sign = party.cx.debug_bounds("listening").unwrap();
        let name = format!("{language:?} {height} {scale} {bar}");
        assert_eq!(sign.intersect(&corner), sign, "{name}");
        let dot = party.cx.debug_bounds("listening dot").unwrap();
        assert_eq!(dot.left(), sign.left(), "{name}");
        let word = party.cx.debug_bounds("listening word");
        if let Some(word) = word {
            assert!(word.left() > dot.right(), "{name}");
            assert_eq!(word.right(), sign.right(), "{name}");
        }
        word.is_some()
    };
    for language in Language::ALL {
        assert!(look(language, 600., 1., 0.));
        assert!(look(language, 600., 2., 0.));
        assert!(look(language, 1080., 1., 0.));
        // The letters do not get smaller than 18 there, but the corner does.
        assert!(!look(language, 240., 1., 0.));
    }
    for language in Language::ALL {
        assert!(look(language, 600., 1., 36.));
    }
}
