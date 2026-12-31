//! The size of the window after full screen, on desktops that send one and on others that leave it to the app.

use super::*;

const DISPLAY: Size<Pixels> = size(px(1920.), px(1080.));
const NORMAL: Size<Pixels> = size(px(1100.), px(700.));

impl Party {
    /// A window that somebody has made smaller, on a desktop that may leave its size to the app.
    fn with_window_size(can_be_ours: bool) -> Self {
        let mut party = Self::new(two_songs());
        party.cx.update(|_, cx| {
            party
                .window
                .update(cx, |window, _| window.window_size.can_be_ours = can_be_ours);
        });
        party.cx.simulate_resize(NORMAL);
        party
    }

    fn window_size(&mut self) -> Size<Pixels> {
        self.cx.run_until_parked();
        self.cx.update(|window, _| window.viewport_size())
    }

    fn fill_display(&mut self) {
        self.press(FULL_SCREEN);
        self.cx.simulate_resize(DISPLAY);
        assert_eq!(self.window_size(), DISPLAY);
    }
}

#[test]
fn the_window_gets_its_size_back_when_the_desktop_sends_none() {
    let mut party = Party::with_window_size(true);
    // The second time too.
    for _ in 0..2 {
        party.fill_display();
        party.press(FULL_SCREEN);
        assert_eq!(party.window_size(), NORMAL);
    }
    // Somebody may make it as large as the display by hand.
    party.cx.simulate_resize(DISPLAY);
    assert_eq!(party.window_size(), DISPLAY);
}

#[test]
fn a_size_from_the_desktop_counts() {
    let mut party = Party::with_window_size(true);
    party.fill_display();
    let sent = size(px(1000.), px(650.));
    party.cx.update(|window, _| window.toggle_fullscreen());
    party.cx.simulate_resize(sent);
    assert_eq!(party.window_size(), sent);
    // It is the one from before the next time.
    party.fill_display();
    party.press(FULL_SCREEN);
    assert_eq!(party.window_size(), sent);
}

#[test]
fn a_window_that_was_maximized_stays_large() {
    let mut party = Party::with_window_size(true);
    party.cx.update(|window, _| window.zoom_window());
    party.cx.simulate_resize(DISPLAY);
    party.fill_display();
    party.press(FULL_SCREEN);
    assert_eq!(party.window_size(), DISPLAY);
}

#[test]
fn other_systems_set_the_size_by_themselves() {
    let mut party = Party::with_window_size(false);
    party.fill_display();
    party.press(FULL_SCREEN);
    assert_eq!(party.window_size(), DISPLAY);
}
