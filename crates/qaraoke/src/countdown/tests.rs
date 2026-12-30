//! Runs the countdown with a clock that the test sets, and reads what it draws off screen.

use std::cell::{Cell, RefCell};

use gpui::{BgraImage, Rgba, TextRenderingMode, WindowHandle, px, size};
use jiff::SignedDuration;

use super::*;
use crate::{language::Language, off_screen::OffScreenApp};

const WINDOWS: [(f32, f32); 5] = [
    (960., 600.),
    (1920., 1080.),
    (960., 1400.),
    (2400., 600.),
    (3840., 2160.),
];

/// The steps in which time passes. Shorter than a second, as the frames of a screen are.
const STEP: Duration = Duration::from_millis(250);

/// A screen with one colour that nothing in the countdown has.
struct Below(Entity<Countdown>);

const BELOW: u32 = 0x204060;

impl Render for Below {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().bg(gpui::rgb(BELOW)).child(self.0.clone())
    }
}

struct Screen {
    cx: OffScreenApp,
    window: WindowHandle<Below>,
    countdown: Entity<Countdown>,
    time: Rc<RefCell<Option<ZonedDateTime>>>,
    /// How often an observer was told of a change.
    told: Rc<Cell<usize>>,
}

/// A time in Thailand.
fn time(time: &str) -> Option<ZonedDateTime> {
    Some(format!("{time}[Asia/Bangkok]").parse().unwrap())
}

fn new_year_eve(clock: &str) -> Option<ZonedDateTime> {
    time(&format!("2026-12-31T{clock}"))
}

fn new_year(clock: &str) -> Option<ZonedDateTime> {
    time(&format!("2027-01-01T{clock}"))
}

const GREETING: Option<Moment> = Some(Moment::Greeting { year: 2027 });

impl Screen {
    fn opened_at(now: Option<ZonedDateTime>) -> Self {
        Self::sized(WINDOWS[0], now)
    }

    fn sized(window: (f32, f32), now: Option<ZonedDateTime>) -> Self {
        Self::scaled(window, 2., now)
    }

    /// `scale` is how many pixels of the screen one pixel of the window has along each side.
    fn scaled((width, height): (f32, f32), scale: f32, now: Option<ZonedDateTime>) -> Self {
        let cx = OffScreenApp::new();
        cx.update(|cx| {
            theme::load_font(cx);
            cx.set_text_rendering_mode(TextRenderingMode::Grayscale);
        });
        let time = Rc::new(RefCell::new(now));
        let clock = time.clone();
        let countdown =
            cx.update(|cx| cx.new(|cx| Countdown::new(move || clock.borrow().clone(), cx)));
        let told = Rc::new(Cell::new(0));
        let count = told.clone();
        cx.update(|cx| cx.observe(&countdown, move |_, _| count.set(count.get() + 1)))
            .detach();
        let root = countdown.clone();
        let window = cx
            .open_headless_window(size(px(width), px(height)), |_, cx| cx.new(|_| Below(root)))
            .unwrap();
        cx.platform()
            .window(window.into())
            .unwrap()
            .simulate_scale_factor_change(scale);
        cx.run_until_parked();
        Self {
            cx,
            window,
            countdown,
            time,
            told,
        }
    }

    /// Lets the time pass, for the clock and for the timers of the app.
    fn pass(&mut self, time: Duration) {
        for _ in 0..time.as_millis() / STEP.as_millis() {
            let now = self.time.borrow_mut().take();
            let step = SignedDuration::try_from(STEP).unwrap();
            *self.time.borrow_mut() = now.map(|now| now.checked_add(step).unwrap());
            self.cx.advance_clock(STEP);
            self.cx.run_until_parked_with_frame();
        }
    }

    /// Changes the clock without time that passes for the app, as when a computer slept.
    fn jump(&mut self, now: Option<ZonedDateTime>) {
        *self.time.borrow_mut() = now;
    }

    fn shown(&self) -> Option<Moment> {
        self.countdown.read_with(&*self.cx, |this, _| this.shown)
    }

    fn holds_song(&self) -> bool {
        self.countdown
            .read_with(&*self.cx, |this, _| this.holds_song())
    }

    fn reduce_motion(&mut self) {
        self.cx.update(|cx| cx.set_reduce_motion(true));
        self.cx.run_until_parked();
    }

    fn picture(&mut self) -> BgraImage {
        self.cx.capture_screenshot(self.window.into()).unwrap()
    }
}

fn bgr(color: Rgba) -> [u8; 3] {
    [color.b, color.g, color.r].map(|part| (part * 255.).round() as u8)
}

/// The left, right, top and bottom end of the pixels like this, as a part of the picture.
///
/// It looks at each third pixel of each third row, because the large pictures take long otherwise.
fn ends(picture: &BgraImage, like: impl Fn([u8; 3]) -> bool) -> Option<[f32; 4]> {
    let width = picture.size().width.0 as usize;
    let height = picture.pixels().len() / width;
    let mut ends = None;
    for (y, row) in picture.pixels().chunks(width).enumerate().step_by(3) {
        for (x, [blue, green, red, _]) in row.iter().enumerate().step_by(3) {
            if like([*blue, *green, *red]) {
                let [left, right, top, _] = ends.unwrap_or([x, x, y, y]);
                ends = Some([x.min(left), x.max(right), top, y]);
            }
        }
    }
    let [left, right, top, bottom] = ends?.map(|end| end as f32);
    let (width, height) = (width as f32, height as f32);
    Some([left / width, right / width, top / height, bottom / height])
}

fn has(picture: &BgraImage, color: Rgba) -> bool {
    let color = bgr(color);
    ends(picture, |pixel| pixel == color).is_some()
}

#[test]
fn the_system_clock_gives_the_time_now() {
    let before = Timestamp::now();
    let now = system_clock().expect("the system says its time zone");
    assert!((before..=Timestamp::now()).contains(&now.timestamp()));
}

#[test]
fn opened_five_seconds_before_midnight_it_counts_from_five() {
    let mut screen = Screen::opened_at(new_year_eve("23:59:55"));
    for number in [5, 4, 3, 2, 1] {
        assert_eq!(screen.shown(), Some(Moment::Number(number)));
        screen.pass(Duration::from_secs(1));
    }
    assert_eq!(screen.shown(), GREETING);
    screen.pass(Duration::from_secs(14));
    assert_eq!(screen.shown(), GREETING);
    screen.pass(Duration::from_secs(1));
    assert_eq!(screen.shown(), None);
}

#[test]
fn numbers_change_on_the_full_second_whenever_the_app_was_opened() {
    let mut screen = Screen::opened_at(new_year_eve("23:59:54.750"));
    assert_eq!(screen.shown(), Some(Moment::Number(6)));
    for number in [5, 4, 3] {
        screen.pass(STEP);
        assert_eq!(screen.shown(), Some(Moment::Number(number)));
        screen.pass(Duration::from_millis(750));
        assert_eq!(screen.shown(), Some(Moment::Number(number)));
    }
}

#[test]
fn a_song_waits_from_the_last_ten_seconds_until_the_greeting_is_over() {
    let mut screen = Screen::opened_at(new_year_eve("23:54:59"));
    assert!(!screen.holds_song());
    // The small countdown.
    screen.pass(Duration::from_secs(290));
    assert_eq!(screen.shown(), Some(Moment::Small { seconds: 11 }));
    assert!(!screen.holds_song());

    screen.pass(Duration::from_secs(1));
    for _ in 0..25 {
        assert!(screen.holds_song(), "{:?}", screen.shown());
        screen.pass(Duration::from_secs(1));
    }
    assert!(!screen.holds_song());
}

/// The fireworks draw many frames in this time, which is nothing to tell others about.
#[test]
fn observers_are_told_once_for_each_change() {
    let mut screen = Screen::opened_at(new_year_eve("23:59:48"));
    assert_eq!(screen.told.get(), 0);
    screen.pass(Duration::from_secs(12));
    // 11 seconds left, ten numbers and the greeting.
    assert_eq!((screen.shown(), screen.told.get()), (GREETING, 12));
    screen.pass(Duration::from_secs(14));
    assert_eq!((screen.shown(), screen.told.get()), (GREETING, 12));
    screen.pass(Duration::from_secs(60));
    assert_eq!((screen.shown(), screen.told.get()), (None, 13));
}

#[test]
fn a_change_before_the_first_look_is_not_missed() {
    let cx = OffScreenApp::new();
    let now = Rc::new(RefCell::new(new_year("00:00:14.999")));
    let clock = now.clone();
    let countdown = cx.update(|cx| cx.new(|cx| Countdown::new(move || clock.borrow().clone(), cx)));
    let told = Rc::new(Cell::new(0));
    let count = told.clone();
    cx.update(|cx| cx.observe(&countdown, move |_, _| count.set(count.get() + 1)))
        .detach();

    *now.borrow_mut() = new_year("00:00:15");
    cx.run_until_parked();
    assert!(!countdown.read_with(&*cx, |this, _| this.holds_song()));
    assert_eq!(told.get(), 1);
}

#[test]
fn a_computer_that_wakes_up_during_the_greeting_shows_the_rest_of_it() {
    let mut screen = Screen::opened_at(new_year_eve("22:00:00"));
    screen.jump(new_year("00:00:05"));
    screen.pass(Duration::from_secs(1));
    assert_eq!(screen.shown(), GREETING);
    screen.pass(Duration::from_secs(9));
    assert_eq!(screen.shown(), None);
}

#[test]
fn a_computer_that_wakes_up_later_lets_the_song_go_on() {
    let mut screen = Screen::opened_at(new_year_eve("23:59:55"));
    assert!(screen.holds_song());
    screen.jump(new_year("00:20:00"));
    screen.pass(Duration::from_secs(1));
    assert_eq!((screen.shown(), screen.told.get()), (None, 1));
    assert!(!screen.holds_song());
}

#[test]
fn a_clock_that_is_changed_moves_the_countdown() {
    let mut screen = Screen::opened_at(new_year_eve("23:58:00"));
    for (now, shown) in [
        // Forward into the numbers, back out of them, and into them again.
        (new_year_eve("23:59:52"), Some(Moment::Number(7))),
        (new_year_eve("23:40:00"), None),
        (new_year_eve("23:59:53"), Some(Moment::Number(6))),
        // Another day.
        (time("2026-12-30T23:59:52"), None),
        // The same moment in Japan, where the new year is two hours old, and in Thailand again.
        (
            Some("2027-01-01T01:59:52[Asia/Tokyo]".parse().unwrap()),
            None,
        ),
        (new_year_eve("23:59:52"), Some(Moment::Number(7))),
        // The system does not say the time zone.
        (None, None),
        (new_year("00:00:03"), GREETING),
    ] {
        screen.jump(now.clone());
        screen.pass(Duration::from_secs(1));
        assert_eq!(screen.shown(), shown, "{now:?}");
    }
}

#[test]
fn nothing_is_drawn_when_it_is_not_the_time() {
    let mut screen = Screen::opened_at(new_year_eve("20:00:00"));
    let picture = screen.picture();
    let below = bgr(gpui::rgb(BELOW));
    assert!(picture.pixels().iter().all(|pixel| pixel[..3] == below));
}

#[test]
fn the_small_time_stays_in_its_corner() {
    for window in WINDOWS {
        let mut screen = Screen::sized(window, new_year_eve("23:55:00"));
        let picture = screen.picture();
        assert!(has(&picture, theme::Theme::Night.colors().accent));
        let below = bgr(gpui::rgb(BELOW));
        let [left, right, top, bottom] = ends(&picture, |pixel| pixel != below).unwrap();
        assert!(
            left > 0.75 && right < 0.995,
            "{window:?}: {left} to {right}"
        );
        assert!(top > 0.01 && bottom < 0.12, "{window:?}: {top} to {bottom}");
        // Large enough to read from a sofa.
        assert!(bottom - top > 0.05, "{window:?}: {top} to {bottom}");
    }
}

#[test]
fn a_number_fills_the_screen() {
    for window in WINDOWS {
        // The 1 of a 10 is as large as one alone, so the largest pictures are drawn only once.
        for (number, scale) in [(10, 1.), (10, 2.), (1, 1.)] {
            let now = new_year_eve(&format!("23:59:{}", 60 - number));
            let picture = Screen::scaled(window, scale, now).picture();
            assert!(!has(&picture, gpui::rgb(BELOW)));
            let color = bgr(theme::Theme::Night.colors().accent);
            let case = format!("{number} in {window:?} at {scale}");
            let text = ends(&picture, |pixel| pixel == color);
            let [left, right, top, bottom] = text.unwrap_or_else(|| panic!("no {case}"));
            assert!(left > 0.02 && right < 0.98, "{case}: {text:?}");
            assert!(top > 0.02 && bottom < 0.98, "{case}: {text:?}");
            assert!((left + right - 1.).abs() < 0.1, "{case}: {text:?}");
            assert!((top + bottom - 1.).abs() < 0.02, "{case}: {text:?}");
            let is_large = bottom - top > 0.6 || (number == 10 && right - left > 0.7);
            assert!(is_large || window.1 > window.0, "{case}: {text:?}");
        }
    }
}

/// A number as text, which every system draws at this size.
struct Text(u32);

impl Render for Text {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        full_screen(cx)
            .text_size(window.viewport_size().height)
            .line_height(relative(1.))
            .text_color(theme::Theme::Night.colors().accent)
            .child(self.0.to_string())
    }
}

#[test]
fn a_number_has_the_shape_of_the_same_text() {
    let area = |picture: BgraImage| {
        let half = bgr(theme::Theme::Night.colors().accent)[1] / 2;
        let inside = picture.pixels().iter().filter(|pixel| pixel[1] > half);
        inside.count() as f32
    };
    for number in 1..=10 {
        let now = new_year_eve(&format!("23:59:{}", 60 - number));
        let shape = area(Screen::scaled(WINDOWS[0], 1., now).picture());

        let mut screen = Screen::scaled(WINDOWS[0], 1., None);
        let window = screen.window.into();
        screen
            .cx
            .update_window(window, |_, window, cx| {
                window.replace_root(cx, |_, _| Text(number))
            })
            .unwrap();
        let text = area(screen.cx.capture_screenshot(window).unwrap());
        // Some systems draw text a little bolder than the font says.
        assert!(
            (shape / text - 1.).abs() < 0.03,
            "{number}: {shape} and {text}"
        );
    }
}

#[test]
fn the_greeting_fits_and_has_fireworks_around_it() {
    let each = |window| Language::ALL.map(|language| (window, language));
    for (window, language) in WINDOWS.into_iter().flat_map(each) {
        let mut screen = Screen::sized(window, new_year("00:00:01"));
        screen.reduce_motion();
        screen.cx.update(|cx| language.show(cx));
        let window = (window, language);
        let picture = screen.picture();
        assert!(!has(&picture, gpui::rgb(BELOW)));
        let color = bgr(theme::Theme::Night.colors().text);
        let text = ends(&picture, |pixel| pixel == color);
        let [left, right, top, bottom] = text.unwrap();
        assert!(left > 0.05 && right < 0.95, "{window:?}: {text:?}");
        assert!(top > 0.2 && bottom < 0.8, "{window:?}: {text:?}");
        assert!(
            right - left > 0.35 || bottom - top > 0.35,
            "{window:?}: {text:?}"
        );
        assert!((left + right - 1.).abs() < 0.05, "{window:?}: {text:?}");

        // The brightest part of each spark is close to its colour, and the text has none.
        let [left, right, ..] = ends(&picture, |[blue, green, red]| {
            blue.abs_diff(red) > 60 && green < 230
        })
        .unwrap();
        assert!(left < 0.2 && right > 0.8, "{window:?}: {left} to {right}");
    }
}

/// Nothing but the clock changes here: the fireworks ask for each next frame.
#[test]
fn fireworks_move_and_stand_still_with_reduced_motion() {
    let mut screen = Screen::opened_at(new_year("00:00:01"));
    let first = screen.picture();
    screen.pass(STEP);
    assert!(first.pixels() != screen.picture().pixels());

    screen.reduce_motion();
    let first = screen.picture();
    screen.pass(Duration::from_secs(3));
    assert!(first.pixels() == screen.picture().pixels());
}

#[test]
fn a_try_shows_the_greeting_with_fireworks_on_any_day() {
    let mut screen = Screen::opened_at(time("2026-12-27T20:00:00.600"));
    screen
        .cx
        .update(|cx| screen.countdown.update(cx, Countdown::toggle_try));
    for number in (1..=10).rev() {
        assert_eq!(screen.shown(), Some(Moment::Number(number)));
        screen.pass(Duration::from_secs(1));
    }
    assert_eq!(screen.shown(), GREETING);
    screen.pass(Duration::from_secs(1));
    let first = screen.picture();
    screen.pass(STEP);
    assert!(first.pixels() != screen.picture().pixels());
    screen.pass(Duration::from_secs(14));
    assert_eq!(screen.shown(), None);
}

#[test]
fn without_a_time_zone_a_try_does_nothing() {
    let mut screen = Screen::opened_at(None);
    screen
        .cx
        .update(|cx| screen.countdown.update(cx, Countdown::toggle_try));
    screen.pass(Duration::from_secs(1));
    assert_eq!(screen.shown(), None);
}
