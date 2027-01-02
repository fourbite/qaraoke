//! Phones that ask for songs, with a real server that only this computer reaches.

use std::{
    io::{Read, Write},
    net::TcpStream,
    sync::atomic::AtomicBool,
    thread,
};

use qaraoke_remote::{Ask, Home, Remote, StartError};
use serde_json::{Value, json};

use super::{offers::at, report::read_codes, taps::with_music, *};
use crate::{
    patience::PATIENCE,
    phones::{NoPhones, Phones},
};

/// The network of the test. It is there and lets the app listen, until the test says something else.
#[derive(Clone, Default)]
pub(super) struct TestNetwork {
    is_gone: Arc<AtomicBool>,
    is_unknown: Arc<AtomicBool>,
    refuses: Arc<AtomicBool>,
    starts: Arc<AtomicU32>,
}

impl Network for TestNetwork {
    fn start(&self, ask: Box<dyn Fn(Ask) + Send + Sync>) -> Result<Remote, StartError> {
        self.starts.fetch_add(1, Ordering::Relaxed);
        if self.is_gone.load(Ordering::Relaxed) {
            Err(StartError::NoHomeNetwork)
        } else if self.is_unknown.load(Ordering::Relaxed) {
            Err(StartError::UnknownNetwork)
        } else if self.refuses.load(Ordering::Relaxed) {
            Err(StartError::System(std::io::Error::other("no")))
        } else {
            Remote::start_alone(ask)
        }
    }

    fn is_there(&self, _: Home) -> bool {
        !self.is_gone.load(Ordering::Relaxed)
    }
}

type Answer = (String, Value);

/// What the page on a phone sends, and the answer. It waits for the app.
fn send(address: &str, key: u8, line: &str, body: &str) -> Answer {
    let rest = address.strip_prefix("http://").unwrap();
    let (host, code) = rest.trim_end_matches('/').split_once('/').unwrap();
    let line = line.replacen(' ', &format!(" /{code}/api/"), 1);
    let mut stream = TcpStream::connect(host).unwrap();
    stream.set_read_timeout(Some(PATIENCE)).unwrap();
    let length = body.len();
    let request = format!(
        "{line} HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\nQaraoke-Phone: {key:032x}\r\n\
         Content-Length: {length}\r\n\r\n{body}"
    );
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    let (head, body) = answer.split_once("\r\n\r\n").unwrap();
    let status = head.split(' ').nth(1).unwrap().to_owned();
    (status, serde_json::from_str(body).unwrap())
}

fn is_open(address: &str) -> bool {
    let host = address.strip_prefix("http://").unwrap();
    TcpStream::connect(host.split('/').next().unwrap()).is_ok()
}

pub(super) fn new_code_key() -> String {
    command("shift-p")
}

impl Party {
    fn phones<T>(&mut self, read: impl FnOnce(&Phones) -> T) -> T {
        let window = self.window.clone();
        self.cx.read(|cx| read(window.read(cx).phones.read(cx)))
    }

    pub(super) fn address(&mut self) -> Option<String> {
        self.phones(|phones| phones.address().map(str::to_owned))
    }

    /// Goes to the row for phones, and opens the settings for it.
    fn select_phones(&mut self) {
        if self.settings().is_none() {
            self.press(&command(","));
        }
        let page = self.settings().unwrap();
        let ends = self.cx.read(|cx| page.read(cx).ends_of_rows(cx));
        let is_phones =
            |heading: &str| [words::PHONES.thai, words::PHONES.english].contains(&heading);
        let place = ends.iter().position(|row| is_phones(&row[0])).unwrap();
        (0..40).for_each(|_| self.press("up"));
        (0..place).for_each(|_| self.press("down"));
    }

    /// Turns phones on in the settings and leaves them. Gives the address.
    pub(super) fn let_phones_in(&mut self) -> String {
        self.select_phones();
        self.press("enter enter");
        self.wait_until(|party| party.address().is_some());
        self.press("escape");
        self.address().unwrap()
    }

    /// Asks as a phone with this key, while the app does what it does.
    pub(super) fn ask(&mut self, address: &str, key: u8, line: &str, body: &str) -> Answer {
        let [address, line, body] = [address, line, body].map(str::to_owned);
        let phone = thread::spawn(move || send(&address, key, &line, &body));
        self.wait_until(|_| phone.is_finished());
        phone.join().unwrap()
    }

    /// Searches for a song on a phone and adds it for this singer. Gives the queue as the phone sees it.
    fn add_from_phone(&mut self, address: &str, key: u8, title: &str, singer: &str) -> Value {
        let (_, songs) = self.ask(address, key, &format!("GET songs?search={title}"), "");
        assert_eq!(songs["songs"][0]["title"], title);
        let body = json!({ "song": songs["songs"][0]["song"], "singer": singer }).to_string();
        let (status, queue) = self.ask(address, key, "POST queue", &body);
        assert_eq!(status, "200");
        queue
    }

    pub(super) fn on_host<T>(&mut self, act: impl FnOnce(&mut Host, &mut Context<Host>) -> T) -> T {
        let window = self.window.clone();
        self.cx.update(|_, cx| {
            let host = window.read(cx).host.clone();
            host.update(cx, act)
        })
    }

    fn path_of(&mut self, title: &str) -> PathBuf {
        let songs = self.on_host(|host, _| host.search(title));
        songs[0].path.clone()
    }

    /// The same as [`Party::add_from_phone`] in no time, and the app did not go on yet. Gives the id.
    pub(super) fn add_at_once(&mut self, title: &str, singer: &str) -> u64 {
        let path = self.path_of(title);
        self.on_host(|host, cx| host.add_for(&path, singer, cx))
            .unwrap()
    }

    /// The song cannot be read from now on, and the library does not know it yet.
    fn lose(&self, title: &str) {
        let file = self.folder.songs().join(title).with_extension("kar");
        fs::remove_file(file).unwrap();
    }

    /// What the idle screen says about a song from a phone.
    fn wish(&mut self) -> Option<String> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let idle = window.read(cx).idle.clone()?;
            Some(idle.read(cx).wish(cx)?.thai)
        })
    }

    fn is_silent(&mut self) -> bool {
        self.leave_alone(ms(1000));
        self.on_host(|host, _| host.is_silent())
    }

    fn singers_waiting(&mut self) -> Vec<Option<String>> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let waiting = window.read(cx).host.read(cx).waiting().iter();
            waiting.map(|entry| entry.singer.clone()).collect()
        })
    }

    fn settings_say(&mut self) -> Option<String> {
        let page = self.settings()?;
        self.cx.read(|cx| page.read(cx).trouble_text(cx))
    }
}

#[test]
fn phones_are_off_until_somebody_has_read_who_can_join() {
    let mut party = Party::new(two_songs());
    party.select_phones();
    assert_eq!(party.selected_setting().as_deref(), Some("ปิด"));
    party.press("enter");
    let question = Some(words::PHONES_QUESTION.thai);
    assert_eq!(party.selected_setting().as_deref(), question);
    // Another row means no.
    party.press("up down");
    assert_eq!(party.selected_setting().as_deref(), Some("ปิด"));
    party.press("enter");
    assert_eq!(party.selected_setting().as_deref(), question);
    let starts = |party: &Party| {
        let room = party.room.lock().unwrap();
        room.network.starts.load(Ordering::Relaxed)
    };
    assert_eq!((starts(&party), party.address()), (0, None));

    party.press("enter");
    party.wait_until(|party| party.address().is_some());
    let on = words::phones(Some(0)).thai;
    assert_eq!(party.selected_setting(), Some(on));
    let address = party.address().unwrap();
    assert_eq!(party.ask(&address, 1, "GET queue", "").0, "200");
    let on = words::phones(Some(1)).thai;
    assert_eq!(party.selected_setting(), Some(on));

    // The next one hears nothing about it, and turns it on with one key.
    party.press("enter");
    assert_eq!(party.selected_setting().as_deref(), Some("ปิด"));
    party.press("enter");
    party.wait_until(|party| party.address().is_some());
    assert_eq!(starts(&party), 2);
    drop_party(party, |folder| {
        let mut party = Party::start(folder, None, Arc::default());
        party.select_phones();
        assert_eq!(party.selected_setting().as_deref(), Some("ปิด"));
        assert_eq!((starts(&party), party.address()), (0, None));
        party.press("enter");
        party.wait_until(|party| party.address().is_some());
    });
}

#[test]
fn turning_phones_off_asks_nothing_when_nothing_can_be_kept() {
    let first = Party::new(two_songs());
    let data = Folder(first.folder.0.clone());
    // The first window has the library.
    let mut party = Party::open(data, None, Arc::default());
    let has_trouble = |party: &mut Party| party.on_host(|host, _| host.library_trouble().is_some());
    party.wait_until(has_trouble);
    party.select_phones();
    let question = Some(words::PHONES_QUESTION.thai);
    party.press("enter");
    assert_eq!(party.selected_setting().as_deref(), question);
    party.press("enter");
    party.wait_until(|party| party.address().is_some());
    party.press("enter");
    assert_eq!(party.selected_setting().as_deref(), Some("ปิด"));
    assert_eq!(party.address(), None);
}

#[test]
fn a_song_from_a_phone_has_its_guest_and_goes_like_any_other() {
    let mut party = Party::new(two_songs());
    let address = party.let_phones_in();
    party.sing("Moon");
    let queue = party.add_from_phone(&address, 1, "Sun", "พี่เอ");
    assert_eq!(queue["on"]["title"], "Moon");
    let sun = &queue["waiting"][0];
    assert_eq!(
        (&sun["title"], &sun["artist"], &sun["singer"], &sun["mine"]),
        (&json!("Sun"), &json!("Malee"), &json!("พี่เอ"), &json!(true))
    );
    assert_eq!(party.singers_waiting(), [Some("พี่เอ".to_owned())]);
    // Songs that are added at the computer are not for this guest.
    party.press("escape escape");
    party.add_to_queue(&["Sun"]);
    assert_eq!(party.singers_waiting(), [Some("พี่เอ".to_owned()), None]);

    party.press("tab");
    party.press(&command("backspace"));
    assert_eq!(party.singers_waiting(), [None]);
    // A guest can take it back too.
    let queue = party.add_from_phone(&address, 1, "Sun", "พี่เอ");
    let take_back = format!("DELETE queue/{}", queue["waiting"][1]["id"]);
    assert_eq!(party.ask(&address, 1, &take_back, "").0, "200");
    assert_eq!(party.singers_waiting(), [None]);
}

#[test]
fn the_first_song_from_a_phone_starts_with_its_stage() {
    let mut party = Party::new(two_songs());
    let address = party.let_phones_in();
    party.leave_alone(HANDS_OFF);
    let queue = party.add_from_phone(&address, 1, "Moon", "Aek");
    // It is on its way, and the same song can be asked for again.
    assert_eq!(queue["waiting"][0]["title"], "Moon");
    party.add_from_phone(&address, 2, "Moon", "Bee");
    party.wait_for("Moon");
    assert!(party.is_on_stage());
    assert_eq!(party.singers_waiting(), [Some("Bee".to_owned())]);
    let window = party.window.clone();
    let singer = |cx: &App| window.read(cx).host.read(cx).singer_on().map(str::to_owned);
    assert_eq!(party.cx.read(singer).as_deref(), Some("Aek"));
}

#[test]
fn a_stage_does_not_come_under_the_hands_of_somebody() {
    // Somebody goes through the list, or has typed a part of a name.
    for (touch, typed, wait) in [("down", "", ms(5000)), ("up", "m", HANDS_OFF)] {
        let mut party = Party::new(two_songs());
        let address = party.let_phones_in();
        party.leave_alone(HANDS_OFF);
        party.press(touch);
        party.cx.simulate_input(typed);
        party.leave_alone(wait);
        party.add_from_phone(&address, 1, "Moon", "Aek");
        party.wait_for("Moon");
        assert!(!party.is_on_stage(), "{touch}");
    }
}

#[test]
fn a_stage_does_not_come_when_somebody_is_there_before_the_song() {
    let mut party = Party::new(two_songs());
    party.leave_alone(HANDS_OFF);
    party.add_at_once("Moon", "Aek");
    assert!(party.song_on().is_none());
    party.press("down");
    party.wait_for("Moon");
    assert!(!party.is_on_stage());

    // Whoever chose the song at the computer still gets the stage.
    let mut party = Party::new(two_songs());
    let path = party.path_of("Moon");
    party.leave_alone(HANDS_OFF);
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        window.update(cx, |window, cx| {
            window.offered = Some(Offered::Song(path));
            window.sing_offered(cx);
            window.touched(cx);
        });
    });
    party.wait_for("Moon");
    assert!(party.is_on_stage());
}

#[test]
fn a_song_that_does_not_open_leaves_the_next_one_its_turn() {
    // It was there alone.
    let mut party = Party::new(two_songs());
    party.lose("Sun");
    party.add_at_once("Sun", "Aek");
    assert!(party.is_silent());
    assert_eq!(party.queue(), ["Sun"]);
    party.add_at_once("Moon", "Bee");
    party.wait_for("Moon");
    assert_eq!(party.queue(), ["Sun"]);

    // The other one came while it was on its way.
    let mut party = Party::new(two_songs());
    party.lose("Sun");
    party.add_at_once("Sun", "Aek");
    party.add_at_once("Moon", "Bee");
    party.wait_for("Moon");
    assert_eq!(party.queue(), ["Sun"]);

    // The same after a song that somebody chose at the computer.
    let mut party = Party::new(two_songs());
    party.lose("Sun");
    let sun = party.path_of("Sun");
    party.on_host(|host, cx| host.sing(&sun, cx));
    party.add_at_once("Moon", "Bee");
    party.wait_for("Moon");

    // Its guest took it back.
    let mut party = Party::new(two_songs());
    let sun = party.add_at_once("Sun", "Aek");
    party.add_at_once("Moon", "Bee");
    party.on_host(|host, cx| host.remove(sun, cx));
    party.wait_for("Moon");
    assert_eq!(party.queue(), Vec::<String>::new());
}

#[test]
fn a_song_from_a_phone_makes_no_sound_while_everything_rests() {
    for before in ["up", "s", &command(","), &command("shift-s")] {
        let mut party = at(two_songs(), "20:15:00");
        if before == "s" {
            party.cx.simulate_input(before);
        } else {
            party.press(before);
        }
        party.leave_alone(REST_AFTER);
        party.add_at_once("Moon", "Aek");
        assert!(party.is_silent(), "{before}");
        assert_eq!(
            party.wish().as_deref(),
            Some("Aek อยากร้อง Moon"),
            "{before}"
        );
        party.cx.run_until_parked_with_frame();
        assert!(
            party.cx.debug_bounds("line").is_some() && party.cx.debug_bounds("offer").is_some()
        );
        // The next one does not start it either.
        party.add_at_once("Sun", "Bee");
        assert!(party.is_silent());
        party.press("enter");
        party.wait_for("Moon");
        assert!(party.is_on_stage());
        assert_eq!(party.queue(), ["Sun"]);
    }
}

/// The music of that page is no song, so the host is silent, but somebody works with it.
#[test]
fn a_song_from_a_phone_waits_until_the_page_for_words_is_closed() {
    // Also after somebody only listened for a long time.
    for (wait, close) in [(ms(5000), "escape escape"), (REST_AFTER, &command("k"))] {
        let mut party = Party::new(with_music(60_000));
        party.open_words();
        party.press("enter enter");
        assert!(party.is_music_on());
        party.leave_alone(wait);
        party.add_at_once("Moon", "Aek");
        party.add_at_once("Sun", "Bee");
        assert!(party.is_silent());
        assert!(party.step().is_some() && party.is_music_on());
        assert_eq!(party.queue(), ["Moon", "Sun"]);
        party.press("escape");
        assert!(party.step().is_some() && party.is_silent());
        party.press(close);
        assert_eq!(party.step(), None);
        party.wait_for("Moon");
        assert_eq!(party.queue(), ["Sun"]);
    }

    // What waited before the page was there still waits for somebody at the computer.
    let mut party = Party::new(with_music(60_000));
    party.leave_alone(REST_AFTER);
    party.add_at_once("Moon", "Aek");
    party.press("down");
    party.press(&command("k"));
    assert!(party.step().is_some());
    party.press(&command("k"));
    assert_eq!(party.step(), None);
    assert!(party.is_silent());
}

#[test]
fn a_song_that_waits_for_an_enter_is_shown_until_it_starts_or_goes() {
    let mut party = at(two_songs(), "20:15:00");
    party.press("up");
    party.leave_alone(REST_AFTER);
    let moon = party.add_at_once("Moon", "Aek");
    assert!(party.is_silent());
    // Another key only leaves the idle screen, and it comes back a minute later.
    party.press("down");
    assert!(!party.is_idle() && party.is_silent());
    party.leave_alone(IDLE_AFTER);
    assert!(party.wish().is_some());
    // After another rest, the next song brings it back.
    party.leave_alone(REST_AFTER);
    assert_eq!(party.wish(), None);
    let sun = party.add_at_once("Sun", "Bee");
    assert!(party.is_silent());
    assert_eq!(party.wish().as_deref(), Some("Aek อยากร้อง Moon"));
    party.on_host(|host, cx| host.remove(moon, cx));
    assert!(party.is_silent());
    assert_eq!(party.wish().as_deref(), Some("Bee อยากร้อง Sun"));
    // Without a song, the idle screen has its own offer again.
    party.on_host(|host, cx| host.remove(sun, cx));
    assert!(party.is_silent() && party.is_idle());
    assert_eq!(party.wish(), None);
    let offered = party.offered().unwrap();
    party.press("enter");
    party.wait_for(&offered);
}

#[test]
fn a_party_that_goes_on_never_waits_for_an_enter() {
    let mut party = at(two_songs(), "20:15:00");
    party.press("up");
    party.leave_alone(REST_AFTER - ms(1));
    party.add_at_once("Moon", "Aek");
    party.wait_for("Moon");

    // A song was on until now, although nobody touched the computer for long.
    let mut party = at(two_songs(), "20:15:00");
    party.sing("Sun");
    party.leave_alone(REST_AFTER);
    party.play(ms(2500));
    assert!(party.is_silent());
    party.add_at_once("Moon", "Aek");
    party.wait_for("Moon");
}

#[test]
fn the_television_says_who_wants_to_sing() {
    let mut party = at(two_songs(), "20:15:00");
    party.move_to_tv();
    party.press("up");
    party.leave_alone(REST_AFTER);
    party.add_at_once("Moon", "Aek");
    assert!(party.is_silent());
    let window = party.window.clone();
    let there = party.cx.read(|cx| {
        let idle = window.read(cx).invitation.clone().unwrap();
        idle.read(cx).wish(cx).map(|wish| wish.english)
    });
    assert_eq!(there.as_deref(), Some("Aek wants to sing Moon"));
}

#[test]
fn a_song_from_a_phone_does_not_cut_a_break_short() {
    let mut party = Party::new(two_songs());
    let address = party.let_phones_in();
    party.sing("Sun");
    party.add_to_queue(&["Moon"]);
    party.play(ms(2500));
    let has_break = |party: &mut Party| {
        let window = party.window.clone();
        party.cx.read(|cx| window.read(cx).between_songs.is_some())
    };
    assert!(has_break(&mut party));
    party.add_from_phone(&address, 1, "Sun", "Aek");
    assert!(has_break(&mut party) && party.song_on().is_none());
    assert_eq!(party.queue(), ["Moon", "Sun"]);
}

#[test]
fn a_song_that_is_gone_is_refused() {
    let mut party = Party::new(two_songs());
    let address = party.let_phones_in();
    party.sing("Moon");
    let (_, songs) = party.ask(&address, 1, "GET songs?search=Sun", "");
    fs::remove_file(party.folder.songs().join("Sun.kar")).unwrap();
    let window = party.window.clone();
    party.cx.read(|cx| window.read(cx).host.read(cx).scan());
    let is_gone = |party: &mut Party| {
        let window = party.window.clone();
        let find = |cx: &App| window.read(cx).host.read(cx).search("Sun").is_empty();
        party.cx.read(find)
    };
    party.wait_until(is_gone);
    let body = json!({ "song": songs["songs"][0]["song"], "singer": "Aek" }).to_string();
    let (status, answer) = party.ask(&address, 1, "POST queue", &body);
    assert_eq!((&*status, &answer["error"]), ("404", &json!("not found")));
    assert_eq!(party.queue(), Vec::<String>::new());
}

#[test]
fn one_key_sends_all_phones_away_on_every_screen() {
    let mut party = Party::new(two_songs());
    // While it is off, the key does nothing and says nothing.
    let before = party.notice();
    party.press(&new_code_key());
    assert_eq!((party.address(), party.notice()), (None, before));

    let first = party.let_phones_in();
    assert_eq!(party.ask(&first, 1, "GET queue", "").0, "200");
    party.sing("Moon");
    party.press(&new_code_key());
    let second = party.address().unwrap();
    assert_ne!(first, second);
    let port = |address: &str| {
        address
            .rsplit_once('/')
            .unwrap()
            .0
            .rsplit_once('/')
            .unwrap()
            .0
            .to_owned()
    };
    assert_eq!(port(&first), port(&second));
    assert_eq!(party.phones(Phones::count), Some(0));
    assert_eq!(party.notice().as_deref(), Some(words::CODE_CHANGED.thai));
    assert!(party.is_on_stage());
    assert_eq!(party.ask(&first, 1, "GET queue", "").0, "404");
    assert_eq!(party.ask(&second, 1, "GET queue", "").0, "200");
    party.press(&command(","));
    party.press(&new_code_key());
    assert_ne!(party.address().unwrap(), second);
}

#[test]
fn the_port_is_closed_after_it_is_turned_off_and_after_the_app() {
    let mut party = Party::new(two_songs());
    let address = party.let_phones_in();
    assert!(is_open(&address));
    party.select_phones();
    party.press("enter");
    assert_eq!(party.address(), None);
    party.wait_until(|_| !is_open(&address));

    party.press("enter");
    party.wait_until(|party| party.address().is_some());
    let address = party.address().unwrap();
    drop_party(party, |_| assert!(!is_open(&address)));
}

#[test]
fn the_port_is_closed_when_the_network_goes_and_the_settings_say_so() {
    let mut party = Party::new(two_songs());
    let address = party.let_phones_in();
    party.leave_alone(ms(10_000));
    assert!(is_open(&address));
    let network = party.room.lock().unwrap().network.clone();
    network.is_gone.store(true, Ordering::Relaxed);
    party.wait_until(|party| party.address().is_none());
    party.wait_until(|_| !is_open(&address));
    // It does not come back by itself.
    network.is_gone.store(false, Ordering::Relaxed);
    party.leave_alone(ms(10_000));
    assert_eq!(party.address(), None);
    party.select_phones();
    let lost = words::no_phones(NoPhones::Lost).thai;
    assert_eq!(party.settings_say().as_deref(), Some(lost));
    party.press("escape");
    party.press(&command(","));
    assert_eq!(party.settings_say(), None);
}

#[test]
fn the_settings_say_why_phones_cannot_join() {
    let mut party = Party::new(two_songs());
    let network = party.room.lock().unwrap().network.clone();
    party.select_phones();
    party.press("enter");
    for (cause, why) in [
        (&network.refuses, NoPhones::Refused),
        (&network.is_unknown, NoPhones::Unknown),
        (&network.is_gone, NoPhones::NoNetwork),
    ] {
        cause.store(true, Ordering::Relaxed);
        party.press("enter");
        party.wait_until(|party| party.settings_say().is_some());
        let text = words::no_phones(why).thai;
        assert_eq!(party.settings_say().as_deref(), Some(text));
        assert_eq!(party.selected_setting().as_deref(), Some("ปิด"));
    }
    for cause in [&network.is_gone, &network.is_unknown, &network.refuses] {
        cause.store(false, Ordering::Relaxed);
    }
    party.press("enter");
    party.wait_until(|party| party.address().is_some());
    assert_eq!(party.settings_say(), None);
}

#[test]
fn only_a_phone_that_is_new_is_told() {
    let mut party = Party::new(two_songs());
    let address = party.let_phones_in();
    let window = party.window.clone();
    let told = Rc::new(std::cell::Cell::new(0));
    let count = told.clone();
    party.cx.update(|_, cx| {
        let phones = window.read(cx).phones.clone();
        cx.observe(&phones, move |_, _| count.set(count.get() + 1))
            .detach();
    });
    for _ in 0..3 {
        party.ask(&address, 1, "GET queue", "");
        party.leave_alone(ms(10_000));
        assert_eq!(told.get(), 1);
    }
}

#[test]
fn off_wins_over_a_start_that_is_not_done() {
    for (presses, is_on) in [(2, false), (3, true)] {
        let mut party = Party::new(two_songs());
        let window = party.window.clone();
        let seen = party.cx.update(|_, cx| {
            let phones = window.read(cx).phones.clone();
            phones.update(cx, |phones, cx| {
                (0..presses).for_each(|_| phones.toggle(cx));
                assert!(!phones.change_code(cx));
                (phones.is_on(), phones.address().map(str::to_owned))
            })
        });
        assert_eq!(seen, (is_on, None));
        party.leave_alone(ms(1000));
        assert_eq!(party.address().is_some(), is_on);
        assert_eq!(party.phones(Phones::is_on), is_on);
    }

    // Nobody hears why something did not work that nobody wants any more.
    let mut party = Party::new(two_songs());
    let network = party.room.lock().unwrap().network.clone();
    network.refuses.store(true, Ordering::Relaxed);
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        let phones = window.read(cx).phones.clone();
        phones.update(cx, |phones, cx| (0..2).for_each(|_| phones.toggle(cx)));
    });
    party.leave_alone(ms(1000));
    assert_eq!(network.starts.load(Ordering::Relaxed), 1);
    assert!(!party.phones(Phones::is_on));
    assert_eq!(party.phones(Phones::trouble), None);
}

fn drawn_with_phones() -> (Party, OffScreenApp, String) {
    let room = Arc::new(Mutex::new(Room {
        time: Some(new_year::eve("20:15:00")),
        ..Room::default()
    }));
    let folder = two_songs();
    let (mut party, screen) = drawn_party_in(folder, room);
    party.use_sound_font();
    party.add_folder();
    let address = party.let_phones_in();
    (party, screen, address)
}

#[test]
fn the_settings_have_the_code_and_the_address() {
    let (mut party, mut screen, address) = drawn_with_phones();
    for language in [Language::Thai, Language::English] {
        party.cx.update(|_, cx| language.show(cx));
        party.select_phones();
        let shown = picture(&mut party, &mut screen);
        assert_eq!(read_codes(&shown), std::slice::from_ref(&address));
        let part = |party: &mut Party, name| party.cx.debug_bounds(name).unwrap();
        let (text, code) = (part(&mut party, "address"), part(&mut party, "code"));
        let panel = part(&mut party, "phones");
        assert!(text.right() < code.left() && code.right() <= px(960.));
        assert!(panel.top() <= code.top() && code.bottom() <= panel.bottom());
        // The address is larger than the text around it, which is 19.2 high at this size of the window.
        let height = f32::from(text.size.height);
        assert!((height - 19.2 * 1.4 * 1.5).abs() < 1., "{height}");
        // 25 squares and 4 free ones on each side, each of whole dots.
        let square = (19.2 * 9. * shown.scale / 33.).floor() / shown.scale;
        assert_eq!(code.size, size(px(square * 33.), px(square * 33.)));
        assert!(shown.count(text, TEXT) > 0 && shown.count(text, ACCENT) > 0);
        // The row that was used is still in sight.
        let page = party.settings().unwrap();
        let ends = party.cx.read(|cx| page.read(cx).ends_of_rows(cx));
        let place = ends
            .iter()
            .position(|row| row[0] == *words::PHONES.of(language));
        let row = part(&mut party, format!("setting {}", place.unwrap()).leak());
        assert!(row.top() >= panel.bottom() && row.bottom() <= part(&mut party, "foot").top());
        assert!(shown.count(row, ACCENT) > 0);
        party.press("escape");
    }
}

#[test]
fn the_code_does_not_push_the_row_out_of_sight() {
    let (mut party, mut screen) = drawn_party(two_songs());
    party.select_phones();
    let page = party.settings().unwrap();
    let ends = party.cx.read(|cx| page.read(cx).ends_of_rows(cx));
    let place = ends.iter().position(|row| row[0] == words::PHONES.thai);
    let row: &str = format!("setting {}", place.unwrap()).leak();
    // It is the last one in sight, so the code would push it out below.
    picture(&mut party, &mut screen);
    assert!(party.cx.debug_bounds(row).is_some());
    party.press("enter enter");
    party.wait_until(|party| party.address().is_some());
    let shown = picture(&mut party, &mut screen);
    let part = |party: &mut Party, name| party.cx.debug_bounds(name).unwrap();
    let (panel, foot) = (part(&mut party, "phones"), part(&mut party, "foot"));
    let after = party.cx.debug_bounds(row).expect("the row is in sight");
    assert!(after.top() >= panel.bottom() && after.bottom() <= foot.top());
    assert!(shown.count(after, ACCENT) > 0);
}

#[test]
fn what_to_check_is_there_until_a_phone_is() {
    let mut party = Party::new(two_songs());
    let address = party.let_phones_in();
    party.select_phones();
    let has_hint = |party: &mut Party| {
        party.cx.run_until_parked_with_frame();
        party.cx.debug_bounds("what to check").is_some()
    };
    assert!(has_hint(&mut party));
    party.ask(&address, 1, "GET queue", "");
    assert!(!has_hint(&mut party));
}

#[test]
fn the_clock_and_the_break_have_the_code_and_the_stage_has_none() {
    let (mut party, mut screen, address) = drawn_with_phones();
    let codes = |party: &mut Party, screen: &mut OffScreenApp| read_codes(&picture(party, screen));
    party.press("up");
    party.leave_alone(ms(60_000));
    assert!(party.is_idle());
    assert_eq!(
        codes(&mut party, &mut screen),
        std::slice::from_ref(&address)
    );
    let place = |party: &mut Party| party.cx.debug_bounds("phones").unwrap();
    let before = place(&mut party);
    party.leave_alone(ms(60_000));
    assert_eq!(
        codes(&mut party, &mut screen),
        std::slice::from_ref(&address)
    );
    // It moves with the clock, and never out of the window.
    let after = place(&mut party);
    assert_ne!(before.origin, after.origin);
    for part in [before, after] {
        assert!(part.right() <= px(960.) && part.bottom() <= px(600.));
    }
    // Everything but one line goes after 15 minutes.
    party.leave_alone(ms(14 * 60_000));
    assert!(codes(&mut party, &mut screen).is_empty());

    party.sing("Sun");
    assert!(party.is_on_stage());
    assert!(codes(&mut party, &mut screen).is_empty());
    party.press("escape escape");
    party.add_to_queue(&["Moon"]);
    party.press("escape escape");
    party.play(ms(2500));
    assert!(party.is_on_stage());
    assert_eq!(codes(&mut party, &mut screen), [address]);
    // An old code goes at once.
    party.press(&new_code_key());
    let address = party.address().unwrap();
    assert_eq!(codes(&mut party, &mut screen), [address]);
}

#[test]
fn the_television_has_the_code_too() {
    let mut party = at(two_songs(), "20:15:00");
    party.let_phones_in();
    party.move_to_tv();
    party.cx.run_until_parked_with_frame();
    let window = party.second().unwrap();
    let mut tv = VisualTestContext::from_window(window, &party.cx);
    tv.run_until_parked_with_frame();
    assert!(tv.debug_bounds("phones").is_some());
    party.sing("Moon");
    tv.run_until_parked_with_frame();
    assert!(tv.debug_bounds("phones").is_none());
}
