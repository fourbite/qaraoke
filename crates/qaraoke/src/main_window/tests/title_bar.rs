//! The title bar that the app draws where the desktop does not.

use gpui::{Bounds, Decorations, Modifiers, MouseButton, ResizeEdge, Tiling, point};

use super::{
    microphone::room,
    new_year::{at, eve, room_at},
    score::{RIGHT, tunes},
    summary::key_for_it,
    taps::add_music,
    *,
};
use crate::microphones::Permission;

const OURS: Decorations = Decorations::Client {
    tiling: Tiling {
        top: false,
        left: false,
        right: false,
        bottom: false,
    },
};

impl super::Party {
    /// Leaves the title bar to the app, as GNOME does.
    pub(super) fn draw_title_bar(&mut self) {
        self.decorate(OURS);
    }

    fn decorate(&mut self, decorations: Decorations) {
        let window = self.cx.platform_window();
        window.simulate_decorations_change(decorations);
        self.cx.run_until_parked_with_frame();
    }

    fn piece(&mut self, name: &'static str) -> Option<Bounds<Pixels>> {
        self.cx.update(|window, _| window.refresh());
        self.cx.run_until_parked_with_frame();
        self.cx.debug_bounds(name)
    }

    /// Opens a page from any other one, with something on it that stands still.
    fn open_page(&mut self, page: Keys) {
        self.press("escape escape escape");
        match page {
            Keys::Picker => {}
            Keys::Settings => self.press(&command(",")),
            Keys::Report => self.press(&command("r")),
            Keys::Summary => self.press(&key_for_it()),
            Keys::Stage => {
                self.sing("Rest");
                self.press("space");
            }
            Keys::Song => {
                self.sing("Rest");
                self.press(&command("i"));
            }
            Keys::Break => {
                self.end_song_before(&["Rest"]);
                self.press("space");
            }
            Keys::Score => self.sing_along("Tune", Some(RIGHT)),
            Keys::Idle => self.cx.advance_clock(Duration::from_secs(61)),
            Keys::Taps => self.open_words(),
        }
        self.cx.run_until_parked();
        assert_eq!(self.keys(), page);
    }

    fn click_on(&mut self, name: &'static str) {
        let place = self.piece(name).unwrap().center();
        self.cx.simulate_click(place, Modifiers::default());
        self.cx.run_until_parked_with_frame();
    }
}

#[test]
fn the_bar_is_there_only_where_the_desktop_has_none() {
    let mut party = Party::new(two_songs());
    assert!(party.piece("title-bar").is_none() && party.piece("BottomRight").is_none());
    let window = party.cx.update(|window, _| window.viewport_size());

    party.decorate(OURS);
    let bar = party.piece("title-bar").unwrap();
    assert_eq!(
        (bar.origin, bar.size.width),
        (point(px(0.), px(0.)), window.width)
    );
    // The search and the last hints are both in sight below it.
    let room = party.cx.update(|window, _| crate::title_bar::room(window));
    assert_eq!(room, size(window.width, window.height - bar.size.height));
    assert!(party.piece("song 0").unwrap().top() > bar.bottom());

    party.press("f11 cmd-ctrl-f");
    assert!(party.cx.update(|window, _| window.is_fullscreen()));
    assert!(party.piece("title-bar").is_none());
    assert_eq!(
        party.cx.update(|window, _| crate::title_bar::room(window)),
        window
    );
}

/// The page after this one. A new page does not compile until it is here, and so in the test below.
fn page_after(page: &Keys) -> Option<Keys> {
    match page {
        Keys::Picker => Some(Keys::Settings),
        Keys::Settings => Some(Keys::Report),
        Keys::Report => Some(Keys::Summary),
        Keys::Summary => Some(Keys::Idle),
        Keys::Idle => Some(Keys::Score),
        Keys::Score => Some(Keys::Taps),
        Keys::Taps => Some(Keys::Song),
        Keys::Song => Some(Keys::Stage),
        Keys::Stage => Some(Keys::Break),
        Keys::Break => None,
    }
}

/// A page that asks for the size of the whole window, and not for [`crate::title_bar::room`], is larger with the bar.
#[test]
fn every_page_is_the_same_below_the_bar_as_in_a_window_of_that_size() {
    let mut others = Vec::new();
    let mut compare = |party: &mut Party, screen: &mut OffScreenApp, page: String| {
        party.decorate(Decorations::Server);
        party.cx.simulate_resize(size(px(960.), px(564.)));
        let alone = picture(party, screen);
        party.draw_title_bar();
        party.cx.simulate_resize(size(px(960.), px(600.)));
        let below = picture(party, screen);
        let width = below.image.size().width.0 as usize;
        let bar = (36. * below.scale) as usize * width;
        let (alone, below) = (alone.image.pixels(), &below.image.pixels()[bar..]);
        assert_eq!(alone.len(), below.len(), "{page}");
        if alone != below {
            others.push(page);
        }
    };
    for page in std::iter::successors(Some(Keys::Picker), page_after) {
        let folder = tunes();
        add_music(&folder, 60_000);
        let (mut party, mut screen) = drawn_party_in(folder, room(Permission::Given));
        party.use_sound_font();
        party.add_folder();
        party.choose_microphone("Mic");
        party.open_page(page);
        compare(&mut party, &mut screen, format!("{page:?}"));
        if page == Keys::Taps {
            party.press("enter");
            assert_eq!(party.step(), Some(crate::tap_page::Step::Taps));
            compare(&mut party, &mut screen, "the taps on the words".to_owned());
        }
    }
    let (mut party, mut screen) = drawn_party_in(two_songs(), room_at(eve("20:00:00")));
    party.use_sound_font();
    party.add_folder();
    party.turn_moving_on();
    party.sing("Moon");
    party.press("space");
    compare(&mut party, &mut screen, "the moving picture".to_owned());
    // The fireworks are there, and the clock stands still.
    party.set_time(at("2027-01-01T00:00:02"));
    compare(&mut party, &mut screen, "the new year".to_owned());
    assert_eq!(others, Vec::<String>::new());
}

#[test]
fn the_bar_moves_enlarges_and_hides_the_window() {
    let mut party = Party::new(two_songs());
    party.decorate(OURS);
    let window = party.cx.platform_window();
    let place = party.piece("title-bar").unwrap().center();
    let press = |party: &mut Party| {
        let (left, none) = (MouseButton::Left, Modifiers::default());
        party.cx.simulate_mouse_down(place, left, none);
        party.cx.simulate_mouse_up(place, left, none);
    };
    press(&mut party);
    assert_eq!(window.window_move_count(), 1);

    party.click_on("minimize");
    assert_eq!(window.minimize_count(), 1);
    party.click_on("maximize");
    assert!(party.cx.update(|window, _| window.is_maximized()));
    assert!(
        party.piece("BottomRight").is_none(),
        "it has no edge to pull on"
    );
    party.click_on("maximize");
    assert!(!party.cx.update(|window, _| window.is_maximized()));
    // A click on a button is no start of a move.
    assert_eq!(window.window_move_count(), 1);
    let (right, none) = (MouseButton::Right, Modifiers::default());
    party.cx.simulate_mouse_down(place, right, none);
    assert_eq!(window.window_menu_position(), Some(place));

    party.cx.simulate_event(gpui::MouseDownEvent {
        position: place,
        button: MouseButton::Left,
        click_count: 2,
        ..Default::default()
    });
    assert!(party.cx.update(|window, _| window.is_maximized()));
    assert_eq!(window.window_move_count(), 1);
}

#[test]
fn the_bar_closes_the_app() {
    let mut party = Party::new(two_songs());
    party.decorate(OURS);
    let place = party.piece("close").unwrap().center();
    party.cx.simulate_click(place, Modifiers::default());
    assert!(party.cx.windows().is_empty());
}

#[test]
fn every_edge_can_be_pulled() {
    let mut party = Party::new(two_songs());
    party.decorate(OURS);
    let window = party.cx.update(|window, _| window.viewport_size());
    let (right, bottom) = (window.width, window.height);
    let zero = px(0.);
    use ResizeEdge::*;
    for (edge, corner, size) in [
        (Top, point(zero, zero), size(right, px(6.))),
        (Bottom, point(zero, bottom - px(6.)), size(right, px(6.))),
        (Left, point(zero, zero), size(px(6.), bottom)),
        (Right, point(right - px(6.), zero), size(px(6.), bottom)),
        (TopLeft, point(zero, zero), size(px(12.), px(12.))),
        (
            TopRight,
            point(right - px(12.), zero),
            size(px(12.), px(12.)),
        ),
        (
            BottomLeft,
            point(zero, bottom - px(12.)),
            size(px(12.), px(12.)),
        ),
        (
            BottomRight,
            point(right - px(12.), bottom - px(12.)),
            size(px(12.), px(12.)),
        ),
    ] {
        let name: &'static str = Box::leak(format!("{edge:?}").into_boxed_str());
        assert_eq!(party.piece(name), Some(Bounds::new(corner, size)), "{name}");
    }
}

#[test]
fn the_desktop_knows_the_window_by_the_name_of_the_app() {
    let bounds = Bounds::new(point(px(0.), px(0.)), size(px(1280.), px(800.)));
    let options = options(bounds);
    assert_eq!(options.window_bounds.unwrap().get_bounds(), bounds);
    assert_eq!(options.window_min_size, Some(size(px(960.), px(600.))));
    assert_eq!(options.app_id.as_deref(), Some("dev.fourbite.qaraoke"));
    assert_eq!(options.titlebar.unwrap().title.unwrap(), words::APP_NAME);
}
