//! The page that reports a problem, the line that leads to it after a bad end, and the log in the settings.

use super::{new_year::eve, *};
use crate::{
    report::{HELP, KNOWN_PROBLEMS},
    report_page::ReportPage,
};

const THAI: Language = Language::Thai;

fn crash() -> Report {
    Report {
        version: "0.2.0".to_owned(),
        system: "macos Version 27.2 (Build 26C5035a) aarch64".to_owned(),
        code: Some("QK-7F3A".to_owned()),
        plugins: 0,
    }
}

fn unfinished(code: Option<&str>) -> Option<Unfinished> {
    let code = code.map(str::to_owned);
    Some(Unfinished { code })
}

/// A computer on which the last run ended like this.
fn room_after(unfinished: Option<Unfinished>) -> Arc<Mutex<Room>> {
    Arc::new(Mutex::new(Room {
        unfinished,
        report: crash(),
        ..Room::default()
    }))
}

/// The app after a run that ended like this.
fn party_after(unfinished: Option<Unfinished>) -> Party {
    let folder = two_songs();
    let sound_font = folder.sound_font();
    Party::start(folder, Some(sound_font), room_after(unfinished))
}

impl Party {
    pub(super) fn report_page(&mut self) -> Option<Entity<ReportPage>> {
        let window = self.window.clone();
        self.cx.read(|cx| window.read(cx).report.clone())
    }

    /// The link that was opened last.
    pub(super) fn opened_link(&self) -> Option<String> {
        self.cx.platform().opened_url()
    }

    fn is_told(&mut self) -> bool {
        self.picker(Picker::offers_report)
    }

    /// Opens the page, and waits until the files are read.
    fn open_report(&mut self) {
        self.press(&command("r"));
        self.wait_until(|party| {
            let page = party.report_page().expect("the page is open");
            party.cx.read(|cx| page.read(cx).report().is_some())
        });
    }

    /// The next start with the same library, after a run that ended like this.
    fn start_after(self, unfinished: Option<Unfinished>) -> Self {
        let mut next = None;
        drop_party(self, |folder| {
            next = Some(Self::start(folder, None, room_after(unfinished)));
        });
        next.unwrap()
    }
}

#[test]
fn each_way_out_has_the_same_report() {
    let mut party = party_after(None);
    party.copy("before");
    party.open_report();
    assert_eq!(party.opened_link(), None);
    party.press("enter");
    assert_eq!(party.opened_link(), Some(crash().email(THAI)));
    party.press("down enter");
    assert_eq!(party.opened_link(), Some(crash().form()));
    assert_eq!(party.copied().as_deref(), Some("before"));

    party.press("down enter");
    assert_eq!(party.copied(), Some(crash().text(THAI)));
    let page = party.report_page().unwrap();
    assert!(party.cx.read(|cx| page.read(cx).has_copied()));
    party.press("down");
    assert!(!party.cx.read(|cx| page.read(cx).has_copied()));

    party.press("enter");
    assert_eq!(party.opened_link().as_deref(), Some(KNOWN_PROBLEMS));
    party.press("down enter");
    assert_eq!(party.opened_link().as_deref(), Some(HELP));
}

#[test]
fn a_key_that_is_held_down_opens_one_email() {
    let mut party = party_after(None);
    party.open_report();
    party.press("down down down");
    party.hold_down("enter");
    assert_eq!(party.opened_link().as_deref(), Some(KNOWN_PROBLEMS));
    party.hold_down(&command("r"));
    assert!(party.report_page().is_none());
}

#[test]
fn esc_goes_back_to_where_the_report_was_opened() {
    let mut party = Party::new(two_songs());
    party.select_setting(words::REPORT.thai);
    party.press("enter");
    assert!(party.report_page().is_some());
    party.press("escape");
    assert!(party.report_page().is_none() && party.settings().is_some());
    assert_eq!(
        party.selected_setting().as_deref(),
        Some(words::REPORT.thai)
    );
    party.press("enter");
    party.press(&command(","));
    assert!(party.report_page().is_none() && party.settings().is_none());

    party.sing("Moon");
    party.press(&command("r"));
    assert!(party.report_page().is_some());
    party.press("escape");
    assert!(party.is_on_stage());
    assert_eq!(party.song_on().as_deref(), Some("Moon"));

    // A letter is for the search, as on the other pages.
    party.press(&command("r"));
    party.cx.simulate_input("S");
    assert!(party.report_page().is_none() && !party.is_on_stage());
    assert_eq!(party.searched(), "S");
}

#[test]
fn the_clock_does_not_cover_the_report() {
    let mut party = Party::new(two_songs());
    party.open_report();
    party.leave_alone(IDLE_AFTER * 2);
    assert!(!party.is_idle() && party.report_page().is_some());
    party.press("escape");
    party.leave_alone(IDLE_AFTER);
    assert!(party.is_idle());
}

#[test]
fn the_report_does_not_open_behind_the_countdown() {
    let mut party = Party::new(two_songs());
    party.set_time(eve("23:59:55"));
    assert!(party.is_held());
    party.press(&command("r"));
    assert!(party.report_page().is_none());
}

#[test]
fn a_run_that_did_not_end_normally_is_told_until_somebody_goes_on() {
    let ways: [fn(&mut Party); 3] = [
        |party| party.cx.simulate_input("M"),
        |party| party.press(&command("r")),
        |party| {
            // The demo song, without a letter.
            party.press("enter");
            party.wait_until(|party| party.song_on().is_some());
        },
    ];
    for go_on in ways {
        let mut party = party_after(unfinished(Some("QK-7F3A")));
        assert!(party.is_told());
        assert!(party.report_page().is_none());
        go_on(&mut party);
        assert!(!party.is_told());
        party.press("escape escape");
        assert!(!party.is_told());
    }
    assert!(!party_after(None).is_told());
}

#[test]
fn the_same_crash_is_told_once_and_another_one_again() {
    let mut party = party_after(unfinished(Some("QK-0001")));
    assert!(party.is_told());
    for (code, is_told) in [
        (Some("QK-0001"), false),
        (Some("QK-0002"), true),
        (Some("QK-0001"), false),
        // Each time the power goes is another time.
        (None, true),
        (None, true),
    ] {
        party = party.start_after(unfinished(code));
        assert_eq!(party.is_told(), is_told, "{code:?}");
    }
    party = party.start_after(None);
    assert!(!party.is_told());
}

#[test]
fn a_bad_end_is_told_without_a_library_too() {
    let first = Party::new(two_songs());
    let second = Folder(first.folder.0.clone());
    let room = room_after(unfinished(Some("QK-7F3A")));
    let mut party = Party::open(second, None, room);
    party.wait_until(Party::is_told);
    assert!(!party.has_library());
}

#[test]
fn only_the_newest_codes_are_kept() {
    assert_eq!(with_code("", "A").as_deref(), Some("A"));
    assert_eq!(with_code("A B", "C").as_deref(), Some("A B C"));
    assert_eq!(with_code("A B", "A"), None);
    let codes: Vec<_> = (0..20).map(|number| number.to_string()).collect();
    let kept = with_code(&codes.join(" "), "20").unwrap();
    assert!(kept.starts_with("1 2 ") && kept.ends_with(" 19 20"));
}

#[test]
fn the_log_opens_and_is_deleted_after_one_question() {
    let mut party = Party::new(two_songs());
    party.select_setting(words::OPEN_LOG.thai);
    party.press("enter");
    let opened = party.cx.platform().opened_path();
    assert_eq!(opened, Some(party.folder.logs()));

    let deletions = |party: &Party| party.room.lock().unwrap().log_deletions;
    let question = Some(words::DELETE_LOG_QUESTION.thai);
    party.press("down enter");
    assert_eq!(party.selected_setting().as_deref(), question);
    // Another row means no.
    party.press("up down");
    let row = words::DELETE_LOG.thai;
    assert_eq!(party.selected_setting().as_deref(), Some(row));
    party.press("enter");
    assert_eq!(deletions(&party), 0);
    party.press("enter");
    assert_eq!(deletions(&party), 1);
    assert_eq!(party.end_of(row).as_deref(), Some(words::DELETED.thai));

    party.room.lock().unwrap().is_log_free = false;
    party.press("enter enter");
    assert_eq!(party.end_of(row).as_deref(), Some(words::NOT_DELETED.thai));
    party.press("up");
    assert_eq!(party.end_of(row).as_deref(), Some(""));
}

/// Reads the QR codes in a picture, as a phone does.
pub(super) fn read_codes(picture: &Picture) -> Vec<String> {
    let size = picture.image.size();
    let (width, height) = (size.width.0 as usize, size.height.0 as usize);
    let pixels = picture.image.pixels();
    let light = |x: usize, y: usize| {
        let pixel = pixels[y * width + x];
        ((u16::from(pixel[0]) + u16::from(pixel[1]) + u16::from(pixel[2])) / 3) as u8
    };
    let mut image = rqrr::PreparedImage::prepare_from_greyscale(width, height, light);
    let codes = image.detect_grids();
    codes.iter().map(|code| code.decode().unwrap().1).collect()
}

#[test]
fn the_page_of_the_report_is_drawn_with_a_code_for_a_phone() {
    let (mut party, mut screen) = drawn_party_in(two_songs(), room_after(None));
    for language in [Language::Thai, Language::English] {
        party.cx.update(|_, cx| language.show(cx));
        party.open_report();
        let shown = picture(&mut party, &mut screen);
        assert_eq!(read_codes(&shown), [crash().email(language)]);

        let part = |party: &mut Party, name| party.cx.debug_bounds(name).unwrap();
        let (report, code) = (part(&mut party, "report"), part(&mut party, "code"));
        assert!(shown.count(report, TEXT) > 0);
        assert!(report.right() < code.left() && code.right() <= px(960.));
        // Every row is in sight.
        let last = part(&mut party, "way 4");
        assert!(last.bottom() <= px(600.) && report.bottom() <= part(&mut party, "way 0").top());
        assert!(shown.count(part(&mut party, "way 0"), ACCENT) > 0);
        assert!(shown.count(last, TEXT) > 0);
        party.press("escape");
    }
}

#[test]
fn the_page_has_the_theme_and_its_code_stays_dark_on_white() {
    let (mut party, mut screen) = drawn_party_in(two_songs(), room_after(None));
    let bgr = |color: gpui::Rgba| [color.b, color.g, color.r].map(|it| (it * 255.).round() as u8);
    party.open_report();
    for theme in Theme::ALL {
        party.cx.update(|_, cx| theme.show(cx));
        let shown = picture(&mut party, &mut screen);
        assert_eq!(read_codes(&shown), [crash().email(THAI)], "{theme:?}");
        let part = |party: &mut Party, name| party.cx.debug_bounds(name).unwrap();
        let (code, report) = (part(&mut party, "code"), part(&mut party, "report"));
        for color in [[0; 3], [255; 3]] {
            assert!(shown.count(code, color) > 0, "{theme:?}");
        }
        let colors = theme.colors();
        for color in [colors.background, colors.surface, colors.text] {
            assert!(shown.count(report, bgr(color)) > 0, "{theme:?}: {color:?}");
        }
        assert!(shown.count(part(&mut party, "way 0"), bgr(colors.accent)) > 0);
    }
}

#[test]
fn the_line_about_the_last_run_is_drawn() {
    let room = room_after(unfinished(None));
    let (mut party, mut screen) = drawn_party_in(two_songs(), room);
    let shown = picture(&mut party, &mut screen);
    let line = party.cx.debug_bounds("last run").unwrap();
    assert!(shown.count(line, TEXT) > 0);
    assert_eq!(shown.count(line, DANGER), 0);
}
