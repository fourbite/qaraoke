//! The song that the idle screen offers.

use super::{new_year::eve, *};

impl Party {
    pub(super) fn offered(&mut self) -> Option<String> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let idle = window.read(cx).idle.clone()?;
            let song = idle.read(cx).offered()?.title.clone();
            Some(song)
        })
    }

    /// The same for the clock on another display, where nobody can press Enter for it.
    fn offered_there(&mut self) -> Option<String> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let idle = window.read(cx).invitation.clone()?;
            let song = idle.read(cx).offered()?.title.clone();
            Some(song)
        })
    }
}

pub(super) fn at(folder: Folder, clock: &str) -> Party {
    let room = Arc::new(Mutex::new(Room {
        time: Some(eve(clock)),
        ..Room::default()
    }));
    let sound_font = folder.sound_font();
    let mut party = Party::start(folder, Some(sound_font), room);
    party.add_folder();
    party
}

pub(super) fn idle_at(folder: Folder, clock: &str) -> Party {
    let mut party = at(folder, clock);
    party.press("up");
    party.leave_alone(ms(60_000));
    assert!(party.is_idle());
    party
}

#[test]
fn enter_sings_the_song_that_the_idle_screen_offers() {
    let mut party = idle_at(four_songs(), "20:15:00");
    let offered = party.offered().unwrap();
    // The one that the picker has selected is another one half of the time, so both have to be tried.
    party.set_time(eve("20:16:00"));
    let next = party.offered().unwrap();
    assert_ne!(next, offered);
    party.press("enter");
    party.wait_for(&next);
    assert!(party.is_on_stage() && !party.is_idle());
    assert_eq!(party.queue(), Vec::<String>::new());
}

#[test]
fn another_song_is_offered_each_minute_until_all_had_their_turn() {
    let mut party = idle_at(four_songs(), "20:15:00");
    let mut offered = Vec::new();
    for minute in 15..19 {
        party.set_time(eve(&format!("20:{minute}:00")));
        let first = party.offered().unwrap();
        party.set_time(eve(&format!("20:{minute}:58")));
        assert_eq!(party.offered(), Some(first.clone()));
        offered.push(first);
    }
    offered.sort();
    assert_eq!(offered, ["Moon", "Rain", "Star", "Sun"]);
}

#[test]
fn the_offer_stays_when_songs_come_and_changes_when_it_goes() {
    let mut party = idle_at(four_songs(), "20:15:00");
    let offered = party.offered().unwrap();
    for title in ["A", "B", "C"] {
        party.folder.add_song(title, "", 1000);
    }
    let look = |party: &mut Party| {
        let window = party.window.clone();
        party
            .cx
            .read(|cx| window.read(cx).host.read(cx).library().unwrap().scan());
    };
    look(&mut party);
    party.wait_until(|party| party.titles().len() == 7);
    party.leave_alone(ms(1000));
    assert_eq!(party.offered().as_ref(), Some(&offered));
    let file = party.folder.songs().join(&offered).with_extension("kar");
    fs::remove_file(file).unwrap();
    look(&mut party);
    party.wait_until(|party| party.titles().len() == 6);
    party.leave_alone(ms(1000));
    assert!(party.offered().is_some_and(|other| other != offered));
}

#[test]
fn another_key_and_the_mouse_do_not_sing_the_offer() {
    let mut party = idle_at(two_songs(), "20:15:00");
    party.press("space");
    assert!(!party.is_idle());
    // The offer is over, so this Enter is for the picker.
    let selected = party.selected().unwrap();
    party.press("enter");
    party.wait_for(&selected);

    let mut party = idle_at(two_songs(), "20:15:00");
    let position = gpui::point(px(20.), px(20.));
    party.cx.simulate_event(MouseMoveEvent {
        position,
        ..Default::default()
    });
    assert!(!party.is_idle() && party.song_on().is_none());
}

#[test]
fn enter_that_is_held_down_sings_the_offer_only() {
    for has_tv in [false, true] {
        let mut party = at(four_songs(), "20:15:00");
        if has_tv {
            party.move_to_tv();
        }
        party.press("up");
        party.leave_alone(ms(60_000));
        let offered = party.offered().unwrap();
        party.hold_down("enter");
        party.wait_for(&offered);
        assert_eq!(party.queue(), Vec::<String>::new());
    }
}

#[test]
fn the_other_display_offers_a_song_only_while_enter_sings_it() {
    let mut party = at(four_songs(), "20:15:00");
    party.move_to_tv();
    assert_eq!(party.offered_there(), None);
    party.press("up");
    party.leave_alone(ms(60_000));
    assert!(party.offered().is_some());
    assert_eq!(party.offered_there(), party.offered());
    party.press("down");
    assert_eq!(party.offered_there(), None);
}

#[test]
fn enter_under_the_countdown_sings_nothing() {
    let mut party = idle_at(two_songs(), "20:15:00");
    party.set_time(eve("23:59:55"));
    assert!(party.is_held() && party.is_idle());
    party.press("enter");
    party.leave_alone(ms(1000));
    assert_eq!(party.song_on(), None);
    assert_eq!(party.foot().busy, None);
}

#[test]
fn without_a_song_to_offer_enter_only_leaves_the_idle_screen() {
    let folder = Folder::new();
    folder.add_song("Sun", "", 2000);
    let mut party = at(folder, "20:15:00");
    party.sing("Sun");
    party.wait_until(|party| {
        party.play(ms(500));
        party.song_on().is_none()
    });
    party.press("escape");
    party.leave_alone(ms(60_000));
    assert!(party.is_idle());
    assert_eq!(party.offered(), None);
    party.press("enter");
    party.leave_alone(ms(1000));
    assert!(!party.is_idle() && party.song_on().is_none());
}

#[test]
fn a_long_title_does_not_move_the_clock() {
    let folder = Folder::new();
    folder.add_song("Sun", "", 60_000);
    folder.add_song(&"O".repeat(100), "", 60_000);
    let room = Arc::new(Mutex::new(Room {
        time: Some(eve("20:15:00")),
        ..Room::default()
    }));
    let (mut party, mut screen) = drawn_party_in(folder, room);
    party.use_sound_font();
    party.add_folder();
    party.press("up");
    party.leave_alone(ms(60_000));
    let part = |party: &mut Party, name| party.cx.debug_bounds(name).unwrap();
    let mut seen = Vec::new();
    for clock in ["20:15:10", "20:16:10"] {
        party.set_time(eve(clock));
        let shown = picture(&mut party, &mut screen);
        let (clock, offer) = (part(&mut party, "idle"), part(&mut party, "offer"));
        assert!(shown.count(offer, TEXT) > 100);
        assert!(offer.left() >= clock.left() && offer.right() <= clock.right());
        assert!(offer.bottom() <= clock.bottom());
        seen.push((party.offered(), clock.size));
    }
    assert_ne!(seen[0].0, seen[1].0);
    assert_eq!(seen[0].1, seen[1].1);
}
