//! The first start, before there is any song.

use super::*;

const DEMO: &str = "Auld Lang Syne";
/// All that comes with the app, in the order of the list.
pub(super) const SONGS: [&str; 5] = [
    DEMO,
    "Deck the Halls",
    "Happy Birthday to You",
    "ลาวดวงเดือน",
    "สามัคคีชุมนุม",
];

/// The app as somebody has it who just installed it, with sound.
pub(super) fn first_run() -> Party {
    let folder = two_songs();
    let sound_font = folder.sound_font();
    let mut party = Party::start(folder, Some(sound_font), Arc::default());
    party.wait_until(|party| party.empty_list_text() == Some(words::NO_SONGS));
    party
}

#[test]
fn one_key_sings_the_demo_song() {
    for key in ["enter".to_owned(), command("enter")] {
        let mut party = first_run();
        party.press(&key);
        party.wait_until(Party::is_on_stage);
        assert_eq!(party.song_on().as_deref(), Some(DEMO));
        assert!(party.listen(ms(3000)).iter().any(|sample| *sample != 0.));
        assert_eq!(party.position(), ms(3000));
    }
}

#[test]
fn a_new_library_offers_the_demo_song_and_a_folder_and_nothing_else() {
    let folder = two_songs();
    let (mut party, mut screen) = drawn_party(folder);
    party.use_sound_font();
    party.wait_until(|party| party.empty_list_text() == Some(words::NO_SONGS));
    let foot = party.foot();
    assert_eq!((foot.said, foot.hints.len(), foot.busy), (None, 0, None));

    let shown = picture(&mut party, &mut screen);
    let demo = party.cx.debug_bounds("sing demo").unwrap();
    let folder = party.cx.debug_bounds("add folder").unwrap();
    // Enter sings it, so it is the bright one, like a selected song.
    assert!(shown.count(demo, ACCENT) > shown.count(demo, BACKGROUND));
    assert!(shown.count(demo, BACKGROUND) > 0);
    assert_eq!(shown.count(folder, ACCENT), 0);
    assert!(demo.bottom() < folder.top());
    let text_size = theme::text_size(size(px(960.), px(600.)));
    assert!((demo.size.height / text_size - 2.).abs() < 0.1);

    // A click does the same as the key.
    party
        .cx
        .simulate_click(demo.center(), gpui::Modifiers::default());
    party.wait_until(Party::is_on_stage);
    assert_eq!(party.song_on().as_deref(), Some(DEMO));
}

#[test]
fn the_demo_song_stays_away_from_somebody_with_songs() {
    let mut party = first_run();
    party.add_folder();
    assert_eq!(party.titles(), ["Moon", "Sun"]);
    party.cx.run_until_parked_with_frame();
    assert!(party.cx.debug_bounds("sing demo").is_none());

    // A search that finds nothing is no first run.
    party.cx.simulate_input("nothing");
    party.press("enter");
    party.press(&command("enter"));
    party.play(ms(500));
    assert!(!party.is_on_stage());
    assert_eq!((party.song_on(), party.queue()), (None, Vec::new()));
}

#[test]
fn the_demo_song_is_a_song_like_any_other() {
    let mut party = first_run();
    party.press("enter");
    party.wait_until(Party::is_on_stage);
    party.play(ms(100));
    for (keys, value) in [
        ("up", "คีย์ +1"),
        ("shift-right", "ความเร็ว 105%"),
        ("tab", "เสียงนำ ปิด"),
    ] {
        party.press(keys);
        assert_eq!(party.value().as_deref(), Some(value));
    }
    party.wait_until(|party| party.titles() == SONGS);

    // It is found, and what was changed is remembered, the next time too.
    drop_party(party, |folder| {
        let mut party = Party::start(folder, None, Arc::default());
        party.use_sound_font();
        party.wait_until(|party| party.titles() == SONGS);
        party.cx.simulate_input("burns");
        assert_eq!(party.titles(), [DEMO]);
        party.press(&command("enter"));
        party.wait_until(Party::is_on_stage);
        party.press("up");
        assert_eq!(party.value().as_deref(), Some("คีย์ +2"));
        party.press("tab");
        assert_eq!(party.value().as_deref(), Some("เสียงนำ เปิด"));
    });
}

#[test]
fn a_second_press_does_not_start_the_demo_song_again() {
    let mut party = first_run();
    let window = party.cx.windows()[0];
    // Neither has the time to do its work before the next.
    for _ in 0..3 {
        party.cx.dispatch_keystroke(window, key("enter"));
    }
    party.wait_until(Party::is_on_stage);
    party.play(ms(1000));
    assert_eq!(party.position(), ms(1000));
    assert_eq!(party.queue(), Vec::<String>::new());
}

#[test]
fn a_demo_song_that_cannot_be_made_is_told() {
    let folder = two_songs();
    // A file in the place of its folder.
    fs::create_dir_all(folder.0.join("data")).unwrap();
    fs::write(folder.0.join("data/Songs"), "").unwrap();
    let sound_font = folder.sound_font();
    let mut party = Party::start(folder, Some(sound_font), Arc::default());
    party.wait_until(|party| party.empty_list_text() == Some(words::NO_SONGS));
    party.press("enter");
    party.wait_until(Party::has_trouble_notice);
    assert!(party.notice().unwrap().starts_with(DEMO));
    assert!(!party.is_on_stage());
    // It is still there to try again.
    party.cx.run_until_parked_with_frame();
    assert!(party.cx.debug_bounds("sing demo").is_some());
}

impl Party {
    fn has_trouble_notice(&mut self) -> bool {
        self.picker(Picker::has_trouble)
    }
}
