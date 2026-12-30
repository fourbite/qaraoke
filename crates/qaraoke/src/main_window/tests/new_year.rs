//! The night of the new year in the whole window, with a clock that the test sets.

use qaraoke_library::SongSettings;

use super::*;

/// From the last ten seconds until the greeting is over.
const HELD: Duration = ms(25_000);

/// A time in Thailand on 31 December.
pub(super) fn eve(clock: &str) -> ZonedDateTime {
    at(&format!("2026-12-31T{clock}"))
}

pub(super) fn at(time: &str) -> ZonedDateTime {
    format!("{time}[Asia/Bangkok]").parse().unwrap()
}

pub(super) fn room_at(time: ZonedDateTime) -> Arc<Mutex<Room>> {
    Arc::new(Mutex::new(Room {
        time: Some(time),
        ..Room::default()
    }))
}

/// A folder with a song of a minute, called Beat, that has a new note in every half second.
pub(super) fn beat() -> Folder {
    let folder = Folder::new();
    let words = [&[0xFF, 1, 2][..], b"la"].concat();
    let mut events: Vec<(u32, &[u8])> = vec![(0, b"\xFF\x01\x06@TBeat"), (500, &words)];
    for start in (0..60_000).step_by(500) {
        events.push((start, &[0x90, 60, 100]));
        events.push((start + 450, &[0x80, 60, 0]));
    }
    events.push((60_000, &[0xFF, 0x2F, 0]));
    fs::write(folder.songs().join("Beat.kar"), midi(&events)).unwrap();
    folder
}

impl Party {
    pub(super) fn set_time(&mut self, time: ZonedDateTime) {
        self.room.lock().unwrap().time = Some(time);
        // The countdown looks at the clock once a second.
        self.cx.advance_clock(ms(1000));
        self.cx.run_until_parked();
    }

    pub(super) fn is_held(&mut self) -> bool {
        self.countdown(Countdown::holds_song)
    }

    fn countdown<T>(&mut self, read: impl FnOnce(&Countdown) -> T) -> T {
        let window = self.window.clone();
        self.cx.read(|cx| read(window.read(cx).countdown.read(cx)))
    }

    pub(super) fn song_settings(&mut self) -> Option<SongSettings> {
        let window = self.window.clone();
        self.cx
            .read(|cx| window.read(cx).host.read(cx).song_settings())
    }

    pub(super) fn display_holds(&self) -> usize {
        self.room.lock().unwrap().display_holds
    }

    /// Whether anything can be heard in the next half second.
    fn is_heard(&mut self) -> bool {
        let before = self.position();
        self.play(ms(500));
        self.position() != before
    }

    /// The loudest sample of the next half second, in which the app does nothing.
    pub(super) fn loudness(&mut self) -> f32 {
        let mut room = self.room.lock().unwrap();
        let now = room.now;
        let mut samples = vec![0.0_f32; RATE as usize];
        room.renderer.as_mut().unwrap().render(&mut samples, 2, now);
        room.now += ms(500);
        samples
            .iter()
            .fold(0., |loudest, sample| loudest.max(sample.abs()))
    }
}

#[test]
fn a_song_waits_for_midnight_and_goes_on_where_it_was() {
    let mut party = Party::new(beat());
    party.sing("Beat");
    party.set_time(eve("23:59:49"));
    assert!(party.loudness() > 0.01);
    party.play(ms(1000));
    assert!(party.is_held());
    let position = party.position();
    // The notes fade first.
    party.play(ms(2000));
    assert_eq!(party.loudness(), 0.);
    // The keys of the stage do nothing to a song that nobody sees.
    let settings = party.song_settings();
    party.press("up shift-right tab right left");
    assert_eq!(party.song_settings(), settings);
    assert_eq!(party.position(), position);
    party.press("space");
    assert!(!party.is_heard());
    party.press("space enter");
    party.play(ms(18_000));
    assert!(party.is_held());
    assert_eq!(party.position(), position);

    party.play(ms(5000));
    assert!(!party.is_held());
    assert!(party.is_on_stage());
    assert!(party.position() > position);
    assert!(party.position() < position + ms(1500));
    assert!(party.loudness() > 0.01);
}

#[test]
fn a_held_song_that_goes_to_another_place_still_waits() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.set_time(eve("23:59:50"));
    party.play(ms(500));
    let player = party.player();
    party
        .cx
        .update(|_, cx| player.update(cx, Player::go_forward));
    party.play(ms(500));
    assert!(!party.is_heard());
    party.play(HELD);
    assert!(party.is_heard());
}

#[test]
fn a_held_stage_asks_for_no_frames_and_a_released_one_does() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.set_time(eve("23:59:50"));
    party.play(ms(1000));
    party.cx.run_until_parked_with_frame();
    party.cx.run_until_parked_with_frame();
    assert!(!party.cx.run_frame());
    party.play(HELD);
    assert!(party.cx.run_frame());
}

#[test]
fn a_paused_song_stays_paused_after_midnight() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.play(ms(500));
    party.press("space");
    party.set_time(eve("23:59:49"));
    party.play(ms(2000));
    assert!(party.is_held());
    // Enter would go on with it.
    party.press("enter");
    party.play(HELD);
    assert!(!party.is_held());
    assert!(!party.is_heard());
    party.press("space");
    assert!(party.is_heard());
}

#[test]
fn the_next_song_waits_until_the_greeting_is_over() {
    let mut party = Party::new(four_songs());
    party.sing("Moon");
    party.add_to_queue(&["Star"]);
    party.set_time(eve("23:59:51"));
    party.press(&command("right"));
    party.wait_until(|party| party.song_on().as_deref() == Some("Star"));
    assert!(!party.is_heard());
    assert_eq!(party.position(), Duration::ZERO);
    party.set_time(at("2027-01-01T00:00:14"));
    assert!(!party.is_heard());
    party.set_time(at("2027-01-01T00:00:15"));
    assert!(party.is_heard());
}

#[test]
fn an_app_that_opens_five_seconds_before_midnight_holds_its_first_song() {
    let folder = two_songs();
    let sound_font = folder.sound_font();
    let mut party = Party::start(folder, Some(sound_font), room_at(eve("23:59:55")));
    party.add_folder();
    assert!(party.is_held());
    party.cx.simulate_input("Moon");
    party.press("enter");
    party.wait_until(|party| party.song_on().is_some());
    assert!(!party.is_heard());
    party.play(ms(19_000));
    assert!(party.is_held());
    party.play(ms(1000));
    assert!(party.is_heard());
}

#[test]
fn a_song_goes_on_when_the_computer_wakes_up_after_midnight_or_its_clock_goes_back() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    for time in [at("2027-01-01T00:20:00"), eve("23:30:00")] {
        party.set_time(eve("23:59:55"));
        party.play(ms(500));
        assert!(!party.is_heard());
        party.set_time(time);
        assert!(party.is_heard());
    }
}

#[test]
fn a_song_that_ends_as_the_numbers_start_does_not_start_again() {
    let mut party = Party::new(two_songs());
    party.set_time(eve("12:00:00"));
    party.sing("Sun");
    party.play(ms(1900));
    // The speaker has the end of the song, and the app has not noticed yet.
    party.loudness();
    party.press(&command("t"));
    assert!(party.is_held() && party.song_on().is_some());
    party.press(&command("t"));
    // From its start, it would go on for two seconds.
    party.play(ms(500));
    assert_eq!(party.song_on(), None);
    assert!(!party.is_on_stage());
}

#[test]
fn a_speaker_that_is_back_in_the_last_seconds_is_silent_until_the_greeting_is_over() {
    // It goes before the countdown fills the window, or after.
    for is_early in [true, false] {
        let mut party = Party::new(beat());
        party.sing("Beat");
        party.play(ms(2000));
        party.set_time(eve(if is_early { "23:59:40" } else { "23:59:50" }));
        let position = party.position();
        party.unplug();
        party.play(ms(2000));
        assert_eq!(party.position(), position);
        party.set_time(eve("23:59:55"));
        assert!(party.is_held());
        let before = party.speakers_opened();
        party.plug_in();
        party.wait_for_speaker(before);
        assert!(party.is_held());
        assert_eq!(party.loudness(), 0.);
        party.set_time(at("2027-01-01T00:00:14"));
        assert_eq!(party.loudness(), 0.);
        assert_eq!(party.position(), position);
        party.set_time(at("2027-01-01T00:00:15"));
        party.play(ms(500));
        assert_eq!(party.position(), position + ms(500));
        assert!(party.loudness() > 0.01);
    }
}

#[test]
fn the_countdown_can_be_tried_on_both_screens() {
    let mut party = Party::new(two_songs());
    party.set_time(at("2026-12-27T20:00:00.300"));
    party.sing("Moon");
    for is_on_stage in [true, false] {
        assert_eq!(party.is_on_stage(), is_on_stage);
        assert!(party.is_heard());
        party.press(&command("t"));
        assert!(party.is_held());
        party.play(HELD - ms(100));
        assert!(party.is_held());
        party.play(ms(100));
        assert!(!party.is_held());
        assert!(party.is_heard());
        party.press("escape");
    }
    // The same key ends it, and it starts from ten again.
    party.press(&command("t"));
    party.play(ms(3000));
    party.press(&command("t"));
    assert!(!party.countdown(Countdown::is_shown));
    assert!(party.is_heard());
    party.press(&command("t"));
    party.play(HELD - ms(100));
    assert!(party.is_held());
}

#[test]
fn a_try_makes_way_for_the_new_year() {
    let mut party = Party::new(two_songs());
    party.set_time(eve("23:59:45.500"));
    party.press(&command("t"));
    assert!(party.is_held());
    party.play(ms(5000));
    // The greeting of the try would be over at 00:00:10.5.
    party.play(ms(24_000));
    assert!(party.is_held());
    party.play(ms(500));
    assert!(!party.countdown(Countdown::is_shown));
}

#[test]
fn the_keys_of_the_countdown_act_once_while_they_are_held_down() {
    let mut party = Party::new(two_songs());
    party.set_time(eve("12:00:00"));
    let hold = |party: &mut Party, name| {
        for is_held in [false, true, true, true] {
            party.cx.simulate_event(KeyDownEvent {
                keystroke: key(&command(name)),
                is_held,
                prefer_character_input: false,
            });
        }
    };
    hold(&mut party, "t");
    assert!(party.is_held());
    hold(&mut party, "t");
    assert!(!party.is_held());
}

#[test]
fn the_countdown_stays_off_until_it_is_turned_on_again() {
    let mut party = Party::new(two_songs());
    party.set_time(eve("23:58:00"));
    party.select_setting("เปิด");
    party.press("enter");
    assert_eq!(party.selected_setting().as_deref(), Some("ปิด"));
    assert!(!party.countdown(Countdown::is_shown));
    // It can still be tried, and the settings are there again after that.
    party.press("down enter");
    assert!(party.is_held());
    party.press("enter escape");
    assert!(party.is_held());
    party.press(&command("t"));
    assert!(!party.is_held());
    assert!(party.settings().is_some());

    drop_party(party, |folder| {
        let mut party = Party::start(folder, None, room_at(eve("23:58:00")));
        assert!(!party.countdown(Countdown::is_shown));
        party.select_setting("ปิด");
        party.press("enter");
        assert!(party.countdown(Countdown::is_shown));
        drop_party(party, |folder| {
            let mut party = Party::start(folder, None, room_at(eve("23:58:00")));
            assert!(party.countdown(Countdown::is_shown));
        });
    });
}

#[test]
fn the_display_stays_on_for_a_song_and_for_the_countdown() {
    let mut party = Party::new(two_songs());
    party.set_time(eve("23:40:00"));
    assert_eq!(party.display_holds(), 0);
    party.sing("Moon");
    assert_eq!(party.display_holds(), 1);
    party.press("space");
    assert_eq!(party.display_holds(), 0);
    party.press("space");
    assert_eq!(party.display_holds(), 1);
    party.press(&command("right"));
    assert_eq!(party.display_holds(), 0);

    party.set_time(eve("23:54:59"));
    assert_eq!(party.display_holds(), 0);
    party.set_time(eve("23:55:00"));
    assert_eq!(party.display_holds(), 1);
    party.set_time(at("2027-01-01T00:00:14"));
    assert_eq!(party.display_holds(), 1);
    party.set_time(at("2027-01-01T00:00:15"));
    assert_eq!(party.display_holds(), 0);
}

#[test]
fn less_motion_is_what_the_system_says() {
    let mut party = Party::new(two_songs());
    assert!(party.cx.read(|cx| cx.reduce_motion()));
    // The user can change it while the app is open.
    party.cx.update(|_, cx| cx.set_reduce_motion(false));
    party.set_time(eve("12:00:00"));
    party.press(&command("t"));
    assert!(party.cx.read(|cx| cx.reduce_motion()));
}

/// Where the small time can be, which every screen leaves free.
fn corner() -> Bounds<Pixels> {
    let window = size(px(960.), px(600.));
    let width = countdown::corner(window);
    Bounds::new(
        gpui::point(window.width - width, px(0.)),
        size(width, window.height * 0.12),
    )
}

impl Party {
    fn sing_drawn(&mut self, screen: &mut OffScreenApp, title: &str) -> Picture {
        self.sing(title);
        picture(self, screen)
    }
}

#[test]
fn the_small_time_shows_on_every_screen_and_covers_nothing() {
    let folder = Folder::new();
    let long = "O".repeat(100);
    folder.add_song(&long, &long, 60_000);
    folder.add_song("Star", "", 60_000);
    let (mut party, mut screen) = drawn_party_in(folder, room_at(eve("20:00:00")));
    party.add_folder();
    party.use_sound_font();

    let look = |party: &mut Party, screen: &mut OffScreenApp, name: &str| {
        party.set_time(eve("20:00:00"));
        let free = picture(party, screen);
        for color in [ACCENT, TEXT, MUTED] {
            assert_eq!(free.count(corner(), color), 0, "{name} covers its corner");
        }
        party.set_time(eve("23:57:00"));
        let shown = picture(party, screen);
        assert!(shown.count(corner(), ACCENT) > 100, "no time on {name}");
    };
    look(&mut party, &mut screen, "the picker");
    party.cx.simulate_input(&"o".repeat(150));
    look(&mut party, &mut screen, "a long search");
    party.press("escape");
    party.press(&command("e"));
    look(&mut party, &mut screen, "the skipped files");
    party.press(&command("e"));

    let shown = party.sing_drawn(&mut screen, &long);
    assert!(party.is_on_stage());
    // The title is there.
    let top = Bounds::new(gpui::point(px(0.), px(0.)), size(px(960.), px(120.)));
    assert!(shown.count(top, TEXT) > 100 && shown.count(top, MUTED) > 100);
    look(&mut party, &mut screen, "the stage");
    party.press("up");
    look(&mut party, &mut screen, "a new value");
    party.press(&command("i"));
    look(&mut party, &mut screen, "the page of the song");
    party.press("escape");
    party.press(&command(","));
    look(&mut party, &mut screen, "the settings");
    party.press("escape");

    party.press("escape");
    party.add_to_queue(&["Star"]);
    party.press("tab");
    look(&mut party, &mut screen, "the queue");
}
