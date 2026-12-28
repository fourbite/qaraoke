//! The song that people guess on the idle screen, and the rest after 15 minutes.

use super::{
    new_year::eve,
    offers::{at, idle_at},
    *,
};

const MINUTE: Duration = Duration::from_secs(60);

impl Party {
    fn on_idle<T>(&mut self, read: impl FnOnce(&Idle, &App) -> T) -> Option<T> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let idle = window.read(cx).idle.clone()?;
            Some(read(idle.read(cx), cx))
        })
    }

    /// The line of the song to guess.
    fn line(&mut self) -> Option<String> {
        self.on_idle(|idle, _| idle.line().map(str::to_owned))?
    }

    /// What the idle screen says about the song that Enter sings.
    fn says(&mut self) -> Option<&'static str> {
        let text = self.on_idle(|idle, cx| idle.about_song(cx))??;
        Some(text.thai.leak())
    }

    fn place_of_clock(&mut self) -> gpui::Point<Pixels> {
        self.cx.run_until_parked_with_frame();
        self.cx.debug_bounds("idle").unwrap().origin
    }

    fn turn_guessing(&mut self, is_on: bool) {
        self.press(&command(","));
        let page = self.settings().unwrap();
        let ends = self.cx.read(|cx| page.read(cx).ends_of_rows(cx));
        let place = ends.iter().position(|row| row[0] == words::GUESS.thai);
        let place = place.unwrap();
        (0..place).for_each(|_| self.press("down"));
        let before = words::on_or_off(!is_on).thai;
        assert_eq!(self.selected_setting().as_deref(), Some(before));
        self.press("enter");
        let after = words::on_or_off(is_on).thai;
        assert_eq!(self.selected_setting().as_deref(), Some(after));
        self.press("escape");
    }
}

/// Four songs with a line to guess each of them by.
fn songs_to_guess() -> Folder {
    let folder = Folder::new();
    for title in ["Moon", "Rain", "Star", "Sun"] {
        folder.add_song_with(title, "", 60_000, &["too short", &line_of(title)]);
    }
    folder
}

/// Without the title in it.
fn line_of(title: &str) -> String {
    let last = title.chars().next_back().unwrap();
    format!("here are the words {last}")
}

fn asks() -> Option<&'static str> {
    Some(words::WHICH_SONG.thai)
}

fn names(title: &str) -> Option<&'static str> {
    Some(words::offer(title).thai.leak())
}

#[test]
fn a_line_comes_first_and_its_title_after_ten_seconds() {
    let mut party = idle_at(songs_to_guess(), "20:15:00");
    let title = party.offered().unwrap();
    assert_eq!(party.line(), Some(line_of(&title)));
    assert_eq!(party.says(), asks());
    party.leave_alone(ms(9900));
    assert_eq!(party.says(), asks());
    party.leave_alone(ms(100));
    assert_eq!(party.says(), names(&title));
    assert_eq!(party.line(), Some(line_of(&title)));
}

#[test]
fn enter_sings_the_song_before_and_after_its_title_is_there() {
    for wait in [0, 10_000] {
        let mut party = idle_at(songs_to_guess(), "20:15:00");
        let title = party.offered().unwrap();
        party.leave_alone(ms(wait));
        party.press("enter");
        party.wait_for(&title);
        assert!(party.is_on_stage() && !party.is_idle());
    }
}

#[test]
fn a_song_to_guess_stays_for_a_whole_minute_and_then_another_one_comes() {
    let mut party = idle_at(songs_to_guess(), "20:15:58");
    let first = party.offered().unwrap();
    // This takes a second.
    party.set_time(eve("20:16:01"));
    party.leave_alone(ms(58_900));
    assert_eq!(party.offered().as_ref(), Some(&first));
    assert_eq!(party.says(), names(&first));
    party.leave_alone(ms(1100));
    let next = party.offered().unwrap();
    assert_ne!(next, first);
    assert_eq!(party.says(), asks());
}

#[test]
fn without_a_line_that_says_enough_the_song_is_offered_as_before() {
    let mut party = idle_at(four_songs(), "20:15:00");
    let title = party.offered().unwrap();
    assert_eq!(party.line(), None);
    assert_eq!(party.says(), names(&title));
}

#[test]
fn after_fifteen_minutes_everything_stands_still_until_a_key() {
    let mut party = idle_at(songs_to_guess(), "20:15:00");
    assert_eq!(party.display_holds(), 1);
    let before = party.place_of_clock();
    party.leave_alone(MINUTE * 14 - ms(1000));
    assert!(party.line().is_some());
    assert_eq!(party.display_holds(), 1);
    assert_ne!(party.place_of_clock(), before);

    party.leave_alone(ms(1000));
    assert!(party.is_idle());
    assert_eq!((party.line(), party.says()), (None, None));
    assert_eq!(party.display_holds(), 0);
    let rest = party.place_of_clock();
    for _ in 0..20 {
        party.leave_alone(MINUTE);
        // The window can be drawn again for another reason.
        party.cx.update(|window, _| window.refresh());
        assert_eq!(party.place_of_clock(), rest);
    }
    assert_eq!((party.line(), party.display_holds()), (None, 0));

    // Nobody saw which song this would be.
    party.press("enter");
    party.leave_alone(ms(1000));
    assert!(!party.is_idle() && party.song_on().is_none());
    party.leave_alone(MINUTE);
    assert_eq!(party.says(), asks());
    assert_eq!(party.display_holds(), 1);
}

#[test]
fn a_letter_ends_the_rest_and_starts_a_search() {
    let mut party = idle_at(songs_to_guess(), "20:15:00");
    party.leave_alone(MINUTE * 14);
    assert_eq!(party.display_holds(), 0);
    party.cx.simulate_input("m");
    assert!(!party.is_idle());
    assert_eq!(party.searched(), "m");
}

#[test]
fn the_display_is_let_go_when_somebody_comes() {
    let mut party = idle_at(songs_to_guess(), "20:15:00");
    assert_eq!(party.display_holds(), 1);
    party.press("up");
    assert_eq!(party.display_holds(), 0);
    // The fifteen minutes start again too.
    party.leave_alone(MINUTE);
    party.leave_alone(MINUTE * 14 - ms(1000));
    assert_eq!(party.display_holds(), 1);
}

#[test]
fn the_clock_on_the_other_display_rests_and_moves_again_after_a_key() {
    let mut party = at(songs_to_guess(), "20:15:00");
    party.move_to_tv();
    party.press("up");
    party.leave_alone(MINUTE);
    let clock = |party: &mut Party| {
        let window = party.window.clone();
        party.cx.read(|cx| {
            let idle = window.read(cx).invitation.clone().unwrap();
            idle.read(cx).place(cx)
        })
    };
    party.leave_alone(MINUTE * 14);
    let rest = clock(&mut party);
    party.leave_alone(MINUTE * 5);
    assert_eq!(clock(&mut party), rest);
    party.press("up");
    // It goes on from where it was.
    assert_eq!(clock(&mut party), rest);
    party.leave_alone(MINUTE);
    assert_ne!(clock(&mut party), rest);
}

#[test]
fn without_the_game_the_idle_screen_is_as_it_was() {
    let mut party = at(songs_to_guess(), "20:15:00");
    party.turn_guessing(false);
    let is_as_before = |party: &mut Party| {
        party.press("up");
        party.leave_alone(MINUTE);
        let title = party.offered().unwrap();
        assert_eq!((party.line(), party.says()), (None, names(&title)));
        assert_eq!(party.display_holds(), 0);
        let mut places = Vec::new();
        for _ in 0..2 {
            party.leave_alone(MINUTE * 15);
            places.push(party.place_of_clock());
            assert_eq!(party.says(), names(&title));
        }
        assert_ne!(places[0], places[1]);
    };
    is_as_before(&mut party);
    drop_party(party, |folder| {
        let mut party = at(folder, "20:15:00");
        is_as_before(&mut party);
        party.press("up");
        party.turn_guessing(true);
        party.leave_alone(MINUTE);
        assert_eq!(party.says(), asks());
    });
}

#[test]
fn a_long_line_is_cut_off_and_does_not_move_the_clock() {
    let folder = Folder::new();
    folder.add_song_with("Sun", "", 60_000, &["one two three four"]);
    folder.add_song_with("Moon", "", 60_000, &[&"many words ".repeat(11)]);
    let room = Arc::new(Mutex::new(Room {
        time: Some(eve("20:15:00")),
        ..Room::default()
    }));
    let (mut party, mut screen) = drawn_party_in(folder, room);
    party.use_sound_font();
    party.add_folder();
    party.press("up");
    party.leave_alone(MINUTE);
    let part = |party: &mut Party, name| party.cx.debug_bounds(name).unwrap();
    let mut seen = Vec::new();
    for next in ["20:16:00", "20:17:00"] {
        let shown = picture(&mut party, &mut screen);
        let (clock, line) = (part(&mut party, "idle"), part(&mut party, "line"));
        let offer = part(&mut party, "offer");
        assert!(shown.count(line, TEXT) > 100);
        assert!(line.left() >= clock.left() && line.right() <= clock.right());
        assert!(line.bottom() <= offer.top() && clock.right() <= px(960.));
        // Thai needs one and a half times the size of its letters.
        let heights = [line, offer].map(|part| f32::from(part.size.height));
        let expected = [600. * 0.045 * 1.5, 600. * 0.05 * 1.5];
        let is_close = |(a, b): (f32, f32)| (a - b).abs() < 1.;
        assert!(
            heights.into_iter().zip(expected).all(is_close),
            "{heights:?}"
        );
        seen.push((party.offered(), clock.size));
        party.set_time(eve(next));
        party.leave_alone(MINUTE);
    }
    assert_ne!(seen[0].0, seen[1].0);
    assert_eq!(seen[0].1, seen[1].1);
}
