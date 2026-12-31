//! Keys that act once for each press, however long they are held down. On X11 a repeat looks like a press.

use gpui::Modifiers;
use serde_json::json;

use super::{
    plugins_page::{english, package},
    *,
};

impl Party {
    /// Holds a key on a system that marks its repeats, and then as on X11. Each time it has to change `read` once.
    fn changes_once<T: PartialEq>(&mut self, name: &str, read: impl Fn(&mut Self) -> T) {
        for marks_repeats in [true, false] {
            let changes = self.changes_while_held(name, marks_repeats, &read);
            assert_eq!(changes, 1, "{name}, repeats are marked: {marks_repeats}");
            self.let_go_of(name);
        }
    }

    fn has_guide_melody(&mut self) -> bool {
        let window = self.window.clone();
        let settings = |cx: &App| window.read(cx).host.read(cx).song_settings();
        self.cx.read(settings).unwrap().has_guide_melody
    }

    fn has_settings(&mut self) -> bool {
        let window = self.window.clone();
        self.cx.read(|cx| window.read(cx).settings.is_some())
    }
}

#[test]
fn enter_and_space_turn_a_plugin_on_or_off_once() {
    let mut party = Party::start(two_songs(), None, english());
    party.add_plugin(&package(&json!({})));
    party.press("enter");
    party.changes_once("enter", Party::looks_other);
    party.changes_once("space", Party::looks_other);
}

#[test]
fn space_pauses_or_plays_once() {
    let mut party = Party::new(four_songs());
    party.sing("Moon");
    party.changes_once("space", Party::is_playing);
}

#[test]
fn tab_turns_the_guide_melody_on_or_off_once() {
    let mut party = Party::new(band());
    party.sing("Band");
    party.changes_once("tab", Party::has_guide_melody);
}

#[test]
fn a_key_that_works_on_every_screen_acts_once() {
    let mut party = Party::new(two_songs());
    party.changes_once(&command(","), Party::has_settings);
}

/// Shift alone is a key for GPUI too, when it is let go.
#[test]
fn a_tap_on_shift_does_not_make_a_repeat_a_press() {
    let mut party = Party::new(four_songs());
    // Without the keyboard, GPUI makes no press of it.
    party.cx.update(|window, _| window.activate_window());
    party.cx.run_until_parked();
    party.sing("Moon");
    assert_eq!(
        party.changes_while_held("space", false, Party::is_playing),
        1
    );
    party.cx.simulate_modifiers_change(Modifiers::shift());
    party.cx.simulate_modifiers_change(Modifiers::default());
    assert_eq!(
        party.changes_while_held("space", false, Party::is_playing),
        0
    );
}

/// On a Mac the release of a key does not arrive while Cmd is down.
#[test]
fn a_press_counts_without_the_release_before_it_where_repeats_are_marked() {
    let mut party = Party::start(two_songs(), None, english());
    party.add_plugin(&package(&json!({})));
    for _ in 0..2 {
        let changes = party.changes_while_held("left", true, Party::looks_other);
        assert_eq!(changes, 1);
    }
}
