//! The break between two songs, and the screen for when nobody sings.

use super::{
    first_run::{SONGS, first_run},
    new_year::eve,
    *,
};

impl Party {
    /// The seconds that are left of the break.
    fn seconds_left(&mut self) -> Option<u32> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let between_songs = window.read(cx).between_songs.as_ref()?;
            Some(between_songs.read(cx).seconds_left())
        })
    }

    /// How much of the bar is bright.
    fn part(&mut self) -> f32 {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let between_songs = window.read(cx).between_songs.as_ref().unwrap();
            between_songs.read(cx).part()
        })
    }

    /// Whether the break is what people see.
    pub(super) fn sees_break(&mut self) -> bool {
        self.is_on_stage() && self.seconds_left().is_some()
    }

    pub(super) fn is_idle(&mut self) -> bool {
        let window = self.window.clone();
        self.cx.read(|cx| window.read(cx).idle.is_some())
    }

    /// The title and the time in the bar of the picker.
    pub(super) fn bar(&mut self) -> Option<(String, String)> {
        let window = self.window.clone();
        self.cx.update(|_, cx| {
            let picker = window.read(cx).picker.clone();
            picker.update(cx, |picker, cx| picker.bar_texts(cx))
        })
    }

    /// How much of the line above the bar is bright.
    fn bar_part(&mut self) -> Option<f32> {
        let window = self.window.clone();
        self.cx.update(|_, cx| {
            let picker = window.read(cx).picker.clone();
            picker.update(cx, |picker, cx| picker.bar_part(cx))
        })
    }

    /// Lets the short song end while these wait.
    pub(super) fn end_song_before(&mut self, titles: &[&str]) {
        self.sing("Sun");
        self.add_to_queue(titles);
        self.press("escape escape");
        self.end_song();
    }

    fn end_song(&mut self) {
        let is_over = |party: &mut Self| party.song_on().is_none();
        for _ in 0..200 {
            if is_over(self) {
                return;
            }
            self.play(ms(10));
        }
        panic!("the song goes on");
    }

    /// Presses a key and keeps it down for a while.
    pub(super) fn hold_down(&mut self, name: &str) {
        for is_held in [false, true, true, true] {
            self.cx.simulate_event(KeyDownEvent {
                keystroke: key(name),
                is_held,
                prefer_character_input: false,
            });
        }
    }

    fn is_waiting(&mut self) -> bool {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let between_songs = window.read(cx).between_songs.as_ref().unwrap();
            between_songs.read(cx).is_waiting()
        })
    }

    fn is_playing(&mut self) -> bool {
        let player = self.player();
        self.cx.read(|cx| player.read(cx).is_playing())
    }

    /// Nobody does anything for this long.
    pub(super) fn leave_alone(&mut self, time: Duration) {
        self.cx.advance_clock(time);
        self.cx.run_until_parked();
    }
}

fn seconds(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

#[test]
fn a_break_of_ten_seconds_comes_before_the_next_song() {
    let mut party = Party::new(four_songs());
    party.end_song_before(&["Star", "Rain"]);
    assert!(party.sees_break());
    assert_eq!(party.queue(), ["Star", "Rain"]);
    for left in (1..=10).rev() {
        assert_eq!(party.seconds_left(), Some(left));
        assert_eq!(party.display_holds(), 1);
        party.leave_alone(seconds(1));
    }
    party.wait_for("Star");
    assert!(party.is_on_stage() && !party.sees_break());
    assert_eq!(party.queue(), ["Rain"]);
}

#[test]
fn enter_ends_the_break_and_space_makes_it_longer() {
    let mut party = Party::new(four_songs());
    party.end_song_before(&["Sun", "Star"]);
    party.leave_alone(seconds(3));
    party.press("space");
    party.leave_alone(seconds(300));
    assert_eq!(party.seconds_left(), Some(7));
    // It may take all night.
    assert_eq!(party.display_holds(), 0);
    assert!(!party.is_idle());
    party.press("space");
    assert_eq!(party.display_holds(), 1);
    party.leave_alone(seconds(2));
    assert_eq!(party.seconds_left(), Some(5));
    // The second starts again with the count.
    party.leave_alone(ms(500));
    party.press("space space");
    party.leave_alone(ms(900));
    assert_eq!(party.seconds_left(), Some(5));
    party.press("enter");
    party.wait_until(|party| party.song_on().is_some());
    assert!(party.is_on_stage() && !party.sees_break());

    // Also while it waits.
    party.end_song();
    party.press("space enter");
    party.wait_for("Star");
}

#[test]
fn the_picker_stays_during_a_break_and_says_what_comes() {
    let mut party = Party::new(four_songs());
    party.sing("Sun");
    party.add_to_queue(&["Star"]);
    party.cx.simulate_input("mo");
    party.end_song();
    assert!(!party.is_on_stage());
    party.leave_alone(seconds(2));
    let bar = |party: &mut Party| party.bar().map(|(title, text)| format!("{title} {text}"));
    assert_eq!(bar(&mut party).as_deref(), Some("Star เริ่มใน 8 วินาที"));
    assert!((party.part() - 0.2).abs() < 0.001);
    party.cx.run_until_parked_with_frame();
    party.cx.run_until_parked_with_frame();
    assert!(!party.cx.run_frame());
    party.leave_alone(seconds(1));
    assert!(party.cx.run_frame(), "the seconds are drawn");

    // The first Esc clears the search, and the next one goes to the break and back.
    party.press("escape");
    assert_eq!(party.foot().hints.last(), Some(&words::TO_STAGE));
    party.press("escape");
    assert!(party.sees_break());
    party.press("space escape");
    assert!(!party.is_on_stage());
    assert_eq!(bar(&mut party).as_deref(), Some("Star รออยู่"));
    party.press("escape space");
    // A letter looks for a song, and the next one does not take the picker away.
    party.cx.simulate_input("ร");
    assert_eq!(party.searched(), "ร");
    party.wait_for("Star");
    assert!(!party.is_on_stage());
}

#[test]
fn space_that_is_held_down_acts_once() {
    let mut party = Party::new(four_songs());
    party.end_song_before(&["Star"]);
    party.hold_down("space");
    assert!(party.is_waiting() && party.sees_break());
    party.hold_down("space");
    assert!(!party.is_waiting());

    party.press("enter");
    party.wait_for("Star");
    party.hold_down("space");
    assert!(!party.is_playing() && party.is_on_stage());
    party.hold_down("space");
    assert!(party.is_playing());

    // With another key it is not the same key.
    party.press(&command("space"));
    assert!(party.is_playing());

    // The same on the page of the song.
    party.press(&command("i"));
    party.hold_down("space");
    assert!(!party.is_playing() && party.is_on_stage());
    // It wrote nothing, but on the picker it does.
    assert_eq!(party.searched(), "");
    party.press("escape escape");
    party.cx.simulate_input("a");
    party.press("space");
    assert_eq!(party.searched(), "a ");
}

#[test]
fn a_key_skips_the_rest_of_a_break_from_the_picker() {
    let mut party = Party::new(four_songs());
    party.end_song_before(&["Star"]);
    party.press("escape");
    party.press(&command("right"));
    party.wait_until(|party| party.song_on().is_some());
    assert!(party.is_on_stage());
}

#[test]
fn a_break_follows_the_queue_and_ends_with_it() {
    let mut party = Party::new(four_songs());
    party.end_song_before(&["Star", "Rain"]);
    party.press("escape tab");
    party.press(&command("backspace"));
    assert_eq!(party.bar().unwrap().0, "Rain");
    assert!(party.seconds_left().is_some());
    party.press("escape");
    assert!(party.sees_break());
    // The keys are still at the queue.
    party.press("escape");
    party.press(&command("backspace"));
    assert_eq!(party.seconds_left(), None);
    assert!(party.bar().is_none());
    party.leave_alone(seconds(11));
    assert_eq!(party.song_on(), None);
    assert_eq!(party.foot().hints[0], words::SING_NOW);
}

#[test]
fn a_song_chosen_in_a_break_goes_first_and_the_break_goes_on_when_it_does_not_open() {
    let mut party = Party::new(four_songs());
    party.end_song_before(&["Star"]);
    break_song(&party.folder, "Rain");
    party.cx.simulate_input("rain");
    let window = party.cx.windows()[0];
    let counting = party.bar();
    assert_eq!(counting.as_ref().unwrap().0, "Star");
    party.cx.dispatch_keystroke(window, key(&command("enter")));
    // The count to the other song waits, so the bar has nothing of it.
    assert_eq!(party.bar_part(), Some(0.));
    let opening = ("Rain".to_owned(), words::OPENING.thai.to_owned());
    assert_eq!(party.bar(), Some(opening));
    party.wait_until(|party| party.notice().is_some_and(|text| text.starts_with("Rain")));
    assert!(party.seconds_left() > Some(0));
    assert_eq!(party.bar(), counting);
    party.press("escape");
    party.cx.simulate_input("moon");
    party.press(&command("enter"));
    party.wait_for("Moon");
    assert_eq!(party.seconds_left(), None);
    assert_eq!(party.queue(), ["Star"]);
}

/// The keys come before anything is read.
#[test]
fn a_song_chosen_at_the_very_end_of_a_break_leaves_no_silence_when_it_does_not_open() {
    let mut party = Party::new(four_songs());
    party.end_song_before(&["Star"]);
    break_song(&party.folder, "Rain");
    // Nobody waits any longer after the first key.
    party.press("space escape");
    party.cx.simulate_input("rain");
    let window = party.cx.windows()[0];
    for name in ["right", "enter"] {
        party.cx.dispatch_keystroke(window, key(&command(name)));
    }
    assert_eq!(party.foot().busy, Some(words::opening("Rain").thai));
    party.wait_for("Star");
}

#[test]
fn a_speaker_that_is_back_before_the_end_of_a_break_plays_the_next_song() {
    let mut party = Party::new(four_songs());
    party.end_song_before(&["Star"]);
    party.unplug();
    party.play(seconds(3));
    assert!(party.sees_break());
    party.plug_in();
    party.wait_for("Star");
    assert!(party.is_on_stage());
}

#[test]
fn a_break_ends_when_nothing_in_the_queue_opens() {
    let mut party = Party::new(four_songs());
    party.end_song_before(&["Star", "Rain"]);
    take_away(&party.folder, "Star");
    break_song(&party.folder, "Rain");
    party.press("enter");
    party.wait_until(|party| party.seconds_left().is_none());
    assert!(!party.is_on_stage());
    assert_eq!(party.queue(), ["Star"]);
}

#[test]
fn a_break_ends_when_the_files_of_the_queue_are_away() {
    let mut party = Party::new(four_songs());
    party.end_song_before(&["Star", "Rain"]);
    take_away(&party.folder, "Star");
    take_away(&party.folder, "Rain");
    party.press("enter");
    party.wait_until(|party| party.seconds_left().is_none());
    assert!(!party.is_on_stage());
    assert_eq!(party.queue(), ["Star", "Rain"]);
}

#[test]
fn there_is_no_break_before_a_song_that_somebody_chose() {
    let mut party = Party::new(four_songs());
    party.sing("Sun");
    party.add_to_queue(&["Star"]);
    party.cx.simulate_input("moon");
    let (window, player) = (party.cx.windows()[0], party.player());
    party.cx.dispatch_keystroke(window, key(&command("enter")));
    party
        .cx
        .update(|_, cx| player.update(cx, |player, cx| player.stop(cx)));
    assert_eq!(party.foot().busy, Some(words::opening("Moon").thai));
    assert_eq!(party.seconds_left(), None);
}

#[test]
fn a_break_without_sound_ends_and_the_queue_stays() {
    let mut party = Party::new(four_songs());
    party.end_song_before(&["Star"]);
    party.unplug();
    party.wait_until(|party| party.seconds_left().is_none());
    assert!(!party.is_on_stage());
    assert_eq!(party.notice(), Some(words::trouble(Trouble::NoOutput).thai));
    assert_eq!(party.queue(), ["Star"]);
    party.plug_in();
    party.press(&command("right"));
    party.wait_for("Star");
}

#[test]
fn a_song_that_waits_for_a_speaker_is_no_break_and_not_idle() {
    let mut party = Party::new(four_songs());
    party.sing("Moon");
    party.add_to_queue(&["Star"]);
    party.press("escape escape");
    party.unplug();
    party.play(seconds(70));
    assert_eq!(party.song_on().as_deref(), Some("Moon"));
    assert!(party.is_on_stage() && !party.sees_break() && !party.is_idle());
}

#[test]
fn a_break_waits_for_the_greeting() {
    let mut party = Party::new(four_songs());
    party.set_time(eve("23:59:46"));
    party.end_song_before(&["Star"]);
    party.set_time(eve("23:59:50"));
    let left = party.seconds_left();
    assert!(left.is_some());
    // Nobody sees what these would do.
    party.press("enter space");
    party.play(seconds(24));
    assert_eq!((party.seconds_left(), party.song_on()), (left, None));
    party.play(seconds(3));
    assert!(party.seconds_left() < left);
}

#[test]
fn the_idle_screen_comes_after_a_minute_and_a_letter_starts_a_search() {
    let mut party = Party::new(two_songs());
    party.press("down");
    party.leave_alone(ms(59_900));
    assert!(!party.is_idle());
    party.leave_alone(ms(100));
    assert!(party.is_idle());
    party.cx.simulate_input("ร");
    assert!(!party.is_idle());
    assert_eq!(party.searched(), "ร");
}

/// An input method can write without a key that the window hears of.
#[test]
fn text_from_an_input_method_leaves_the_idle_screen() {
    let mut party = Party::new(two_songs());
    party.press("up");
    party.leave_alone(seconds(60));
    assert!(party.is_idle());
    let window = party.window.clone();
    party.cx.update(|gpui_window, cx| {
        let search = window.read(cx).search.clone();
        search.update(cx, |search, cx| {
            search.replace_and_mark_text_in_range(None, "ร", None, gpui_window, cx);
        });
    });
    party.cx.run_until_parked();
    assert!(!party.is_idle());
    assert_eq!(party.searched(), "ร");
}

#[test]
fn the_minute_starts_at_the_end_of_the_last_song() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.play(ms(59_000));
    party.end_song();
    // What is left of the last search does not count as one, and the next letter replaces it.
    assert_eq!(party.searched(), "Moon");
    party.leave_alone(ms(59_900));
    assert!(!party.is_idle());
    party.leave_alone(ms(100));
    assert!(party.is_idle());
    party.cx.simulate_input("s");
    assert_eq!(party.searched(), "s");
}

#[test]
fn other_keys_only_leave_the_idle_screen() {
    let mut party = Party::new(two_songs());
    for keys in ["space", "tab", "escape", "up", "backspace"] {
        party.leave_alone(seconds(60));
        assert!(party.is_idle(), "{keys}");
        party.press(keys);
        assert!(!party.is_idle(), "{keys}");
        assert_eq!((party.searched().as_str(), party.song_on()), ("", None));
        assert_eq!(party.foot().busy, None);
    }
    party.leave_alone(seconds(60));
    party.press(&command(","));
    assert!(party.settings().is_some() && !party.is_idle());
}

#[test]
fn the_mouse_starts_the_minute_again() {
    let mut party = Party::new(two_songs());
    let none = gpui::Modifiers::none;
    let at = |x: f32| gpui::point(px(x), px(300.));
    let touches: [&dyn Fn(&mut Party); 3] = [
        &|party| party.cx.simulate_mouse_move(at(20.), None, none()),
        &|party| party.cx.simulate_click(at(20.), none()),
        &|party| {
            party.cx.simulate_event(gpui::ScrollEvent {
                position: at(20.),
                ..Default::default()
            });
        },
    ];
    for touch in touches {
        party.leave_alone(seconds(50));
        touch(&mut party);
        party.leave_alone(seconds(50));
        assert!(!party.is_idle());
        party.leave_alone(seconds(10));
        assert!(party.is_idle());
        touch(&mut party);
        // The first one may only have told where the mouse is.
        party.cx.run_until_parked();
        assert!(!party.is_idle() || party.is_mouse_at(at(20.)));
        party.press("up");
    }
    // It is where it was.
    party.leave_alone(seconds(60));
    party.cx.simulate_mouse_move(at(20.), None, none());
    assert!(party.is_idle());
    party.cx.simulate_mouse_move(at(21.), None, none());
    assert!(!party.is_idle());
}

impl Party {
    fn is_mouse_at(&mut self, place: gpui::Point<Pixels>) -> bool {
        let window = self.window.clone();
        self.cx.read(|cx| window.read(cx).mouse == Some(place))
    }
}

#[test]
fn the_idle_screen_stays_away_from_everything_else() {
    let mut party = Party::new(two_songs());
    party.press(&command(","));
    party.leave_alone(seconds(130));
    assert!(!party.is_idle(), "in the settings");
    party.press("escape");
    party.leave_alone(seconds(59));
    assert!(!party.is_idle());

    party.cx.simulate_input("mo");
    party.leave_alone(seconds(130));
    assert!(!party.is_idle(), "while searching");

    party.press("enter");
    party.wait_for("Moon");
    party.press("space");
    party.play(seconds(130));
    assert!(!party.is_idle(), "while paused");
    party.press("escape");
    party.play(seconds(130));
    assert!(!party.is_idle(), "behind the picker");
}

#[test]
fn the_offer_of_the_demo_song_stays_however_long_nobody_presses_a_key() {
    let mut party = first_run();
    party.wait_until(|party| party.room.lock().unwrap().opened == 1);
    for _ in 0..30 {
        party.leave_alone(seconds(61));
        assert!(!party.is_idle());
    }
    party.cx.run_until_parked_with_frame();
    assert!(party.cx.debug_bounds("sing demo").is_some());
    party.press("enter");
    party.wait_until(Party::is_on_stage);
    // From then on there are songs, and an invitation to sing makes sense.
    party.press(&command("right"));
    party.wait_until(|party| party.titles() == SONGS);
    party.press("up");
    party.leave_alone(seconds(60));
    assert!(party.is_idle());
}

#[test]
fn without_songs_or_with_a_queue_the_picker_stays() {
    let folder = four_songs();
    let sound_font = folder.sound_font();
    let mut party = Party::start(folder, Some(sound_font), Arc::default());
    party.wait_until(|party| party.room.lock().unwrap().opened == 1);
    party.wait_until(|party| party.empty_list_text() == Some(words::NO_SONGS));
    party.press("up");
    party.leave_alone(seconds(61));
    assert!(!party.is_idle());
    party.add_folder();
    party.sing("Moon");
    party.add_to_queue(&["Star"]);
    drop_party(party, |folder| {
        let mut party = Party::start(folder, None, Arc::default());
        party.wait_until(|party| party.room.lock().unwrap().opened == 1);
        assert_eq!(party.queue(), ["Moon", "Star"]);
        party.press("up");
        party.leave_alone(seconds(61));
        assert!(!party.is_idle());
    });
}

#[test]
fn without_sound_the_picker_goes_on_saying_so() {
    let mut party = Party::start(two_songs(), None, Arc::default());
    party.add_folder();
    // This takes away what the scan found.
    party.press("m backspace");
    party.leave_alone(seconds(61));
    assert!(!party.is_idle());
    assert!(party.foot().is_trouble);
}

#[test]
fn the_idle_screen_goes_when_the_sound_fails() {
    let mut party = Party::new(two_songs());
    party.press("up");
    party.leave_alone(seconds(60));
    assert!(party.is_idle());
    // Another speaker takes over, and nobody has to know.
    let before = party.speakers_opened();
    party.room.lock().unwrap().is_lost = true;
    party.play(seconds(1));
    party.wait_for_speaker(before);
    party.play(seconds(1));
    assert!(party.is_idle());

    party.unplug();
    party.wait_until(|party| !party.is_idle());
    let foot = party.foot();
    assert_eq!(foot.said, Some(words::trouble(Trouble::NoOutput).thai));
    assert!(foot.is_trouble);
    party.leave_alone(seconds(130));
    assert!(!party.is_idle());

    // With sound again, the clock comes back without a key.
    party.plug_in();
    party.use_sound_font();
    party.leave_alone(seconds(60));
    assert!(party.is_idle());
}

#[test]
fn the_break_and_the_idle_screen_are_drawn() {
    let folder = four_songs();
    let long = "O".repeat(100);
    folder.add_song(&long, &long, 60_000);
    let room = Arc::new(Mutex::new(Room {
        time: Some(eve("20:15:00")),
        ..Room::default()
    }));
    let (mut party, mut screen) = drawn_party_in(folder, room);
    party.use_sound_font();
    party.add_folder();
    party.end_song_before(&[&long]);
    let window = Bounds::new(gpui::point(px(0.), px(0.)), size(px(960.), px(600.)));
    let part = |party: &mut Party, name| party.cx.debug_bounds(name).unwrap();
    let shown = picture(&mut party, &mut screen);
    let (title, left) = (
        part(&mut party, "next title"),
        part(&mut party, "seconds left"),
    );
    // A long title takes two lines, and the number is below it in the window.
    assert!(shown.count(title, TEXT) > 1000);
    assert!((title.size.height / px(60. * 1.5) - 2.).abs() < 0.1);
    assert!(title.bottom() <= left.top() && left.bottom() < window.bottom());
    assert!(title.left() > countdown::corner(window.size) - px(1.));
    assert!(shown.count(left, ACCENT) > 100);
    let artist = part(&mut party, "next artist").size.height / theme::text_size(window.size);
    assert!(
        (artist - 1.5 * 1.5).abs() < 0.1,
        "one line, and not {artist}"
    );
    party.press("space");
    let shown = picture(&mut party, &mut screen);
    assert_eq!(shown.count(window, ACCENT), 0);
    assert!(shown.count(left, MUTED) > 100);

    party.press("enter");
    party.wait_for(&long);
    party.press(&command("right"));
    // The clock goes to each side of the window and always leaves the corner of the small time free.
    party.press("escape escape");
    let mut seen = Vec::new();
    for _ in 0..12 {
        party.leave_alone(seconds(60));
        assert!(party.is_idle());
        let shown = picture(&mut party, &mut screen);
        let clock = part(&mut party, "idle");
        assert!(shown.count(clock, TEXT) > 1000 && shown.count(clock, MUTED) > 100);
        assert_eq!(shown.count(window, TEXT), shown.count(clock, TEXT));
        assert!(clock.top() >= px(600. * 0.12) && clock.bottom() <= window.bottom());
        assert!(clock.left() >= px(0.) && clock.right() <= window.right());
        seen.push(clock);
    }
    let lefts = || seen.iter().map(|clock| f32::from(clock.origin.x));
    let far = lefts().fold(0., f32::max) - lefts().fold(960., f32::min);
    assert!(far > 200., "{far}");
    let lowest = seen.iter().map(|clock| f32::from(clock.bottom()));
    let lowest = lowest.fold(0., f32::max);
    assert!(lowest > 540., "{lowest}");
}
