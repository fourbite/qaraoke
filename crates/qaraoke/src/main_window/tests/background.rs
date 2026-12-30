//! The themes, and the picture of one's own behind the lyrics, the break and the clock.

use image::{Rgba, RgbaImage};

use super::{
    new_year::{eve, room_at},
    *,
};
use crate::background::Refusal;

impl Folder {
    pub(super) fn picture(&self, name: &str, color: [u8; 3]) -> PathBuf {
        let [red, green, blue] = color;
        let file = self.0.join(name);
        let picture = RgbaImage::from_pixel(32, 18, Rgba([red, green, blue, 255]));
        picture.save(&file).unwrap();
        file
    }

    pub(super) fn kept_picture(&self) -> PathBuf {
        self.0.join("data").join("background.png")
    }
}

impl Party {
    pub(super) fn theme(&mut self) -> Theme {
        self.cx.read(Theme::current)
    }

    pub(super) fn has_picture(&mut self) -> bool {
        self.cx.read(Background::has_picture)
    }

    pub(super) fn background(&mut self) -> Entity<Background> {
        let window = self.window.clone();
        self.cx.read(|cx| window.read(cx).background.clone())
    }

    pub(super) fn wait_for_picture(&mut self) {
        let background = self.background();
        self.wait_until(|party| party.cx.read(|cx| !background.read(cx).is_busy()));
    }

    /// With a SoundFont, because the row of that says the same without one.
    fn go_to_picture(&mut self) {
        let text = if self.has_picture() {
            words::YOUR_PICTURE
        } else {
            words::NO_FILE
        };
        self.select_setting(text.thai);
    }

    pub(super) fn choose_picture(&mut self, file: PathBuf) {
        self.go_to_picture();
        self.press("enter");
        self.choose_file(file);
        self.wait_for_picture();
    }

    pub(super) fn settings_said(&mut self) -> Option<String> {
        let page = self.settings()?;
        self.cx.read(|cx| page.read(cx).trouble_text(cx))
    }
}

pub(super) fn said(refusal: Refusal) -> Option<String> {
    Some(words::refused_picture(refusal).thai.to_owned())
}

#[test]
fn left_and_right_go_through_the_themes_and_the_choice_is_kept() {
    let mut party = Party::new(two_songs());
    assert_eq!(party.theme(), Theme::Night);
    party.select_setting("กลางคืน");
    party.press("right");
    assert_eq!(party.theme(), Theme::Sea);
    assert_eq!(party.selected_setting().as_deref(), Some("ทะเล"));
    party.press("left left");
    assert_eq!(party.theme(), Theme::Rose);
    drop_party(party, |folder| {
        let mut party = Party::new(folder);
        assert_eq!(party.theme(), Theme::Rose);
        let window = party.window.clone();
        party.cx.update(|_, cx| {
            let host = window.read(cx).host.clone();
            host.update(cx, |host, _| host.set_setting(THEME, "day"));
        });
        drop_party(party, |folder| {
            assert_eq!(Party::new(folder).theme(), Theme::Night);
        });
    });
}

#[test]
fn a_picture_is_copied_and_there_again_the_next_time() {
    let folder = two_songs();
    let original = folder.picture("original.png", [255; 3]);
    let mut party = Party::new(folder);
    assert!(!party.has_picture());
    party.choose_picture(original.clone());
    assert!(party.has_picture());
    assert_eq!(party.selected_setting().as_deref(), Some("ภาพของคุณ"));
    assert_eq!(party.settings_said(), None);
    fs::remove_file(original).unwrap();
    drop_party(party, |folder| {
        let mut party = Party::new(folder);
        party.wait_for_picture();
        assert!(party.has_picture());
        // The key is for the selected row only.
        party.select_setting("กลางคืน");
        party.press(&command("backspace"));
        party.wait_for_picture();
        assert!(party.has_picture());
        party.go_to_picture();
        party.press(&command("backspace"));
        party.wait_for_picture();
        assert!(!party.has_picture());
        assert_eq!(party.selected_setting().as_deref(), Some("ยังไม่ได้เลือก"));
        assert!(!party.folder.kept_picture().exists());
        drop_party(party, |folder| {
            let mut party = Party::new(folder);
            party.wait_for_picture();
            assert!(!party.has_picture());
        });
    });
}

#[test]
fn a_picture_that_does_not_open_leaves_the_one_before_and_says_so() {
    let folder = two_songs();
    let good = folder.picture("good.png", [40; 3]);
    let broken = folder.0.join("broken.png");
    fs::write(&broken, "not a picture").unwrap();
    let mut party = Party::new(folder);
    party.choose_picture(broken.clone());
    assert!(!party.has_picture());
    assert_eq!(party.settings_said(), said(Refusal::Broken));

    party.choose_picture(good);
    assert_eq!(party.settings_said(), None);
    let kept = fs::read(party.folder.kept_picture()).unwrap();
    party.choose_picture(broken);
    assert!(party.has_picture());
    assert_eq!(party.settings_said(), said(Refusal::Broken));
    assert_eq!(fs::read(party.folder.kept_picture()).unwrap(), kept);

    // It was read when the page closes.
    party.press("escape");
    party.press(&command(","));
    assert_eq!(party.settings_said(), None);
}

/// Reading a large one takes a moment, and nobody has to wait on the page for it.
#[test]
fn the_page_says_so_also_when_it_was_closed_too_early() {
    let folder = two_songs();
    let broken = folder.0.join("broken.png");
    fs::write(&broken, "not a picture").unwrap();
    let mut party = Party::new(folder);
    let background = party.background();
    party.cx.update(|_, cx| {
        background.update(cx, |background, cx| background.choose(broken, cx));
    });
    party.wait_for_picture();
    party.press(&command(","));
    assert_eq!(party.settings_said(), said(Refusal::Broken));
}

#[test]
fn the_last_choice_wins() {
    let folder = two_songs();
    let picture = folder.picture("one.png", [40; 3]);
    let mut party = Party::new(folder);
    party.choose_picture(picture.clone());
    drop_party(party, |folder| {
        let mut party = Party::open(folder, None, Arc::default());
        let background = party.background();
        // The one from last time may still be on its way here.
        party.cx.update(|_, cx| {
            background.update(cx, |background, cx| {
                background.choose(picture, cx);
                background.remove(cx);
                assert!(background.is_busy());
            });
        });
        party.wait_for_picture();
        assert!(!party.has_picture());
        assert!(!party.folder.kept_picture().exists());
    });
}

#[test]
fn a_choice_is_kept_when_the_app_ends_right_after_it() {
    for closes_window in [false, true] {
        let folder = two_songs();
        let first = folder.picture("first.png", [40; 3]);
        let last = folder.picture("last.png", [20; 3]);
        let mut party = Party::new(folder);
        party.wait_for_picture();
        let background = party.background();
        party.cx.update(|_, cx| {
            background.update(cx, |background, cx| {
                background.choose(first, cx);
                background.choose(last, cx);
            });
        });
        drop(background);
        assert!(!party.folder.kept_picture().exists());

        let folder = end_app(party, closes_window);
        let kept = image::open(folder.kept_picture()).expect("the copy is whole");
        assert_eq!(kept.into_rgb8().get_pixel(0, 0).0, [20; 3]);
        assert!(!folder.kept_picture().with_extension("new").exists());

        let mut party = Party::new(folder);
        party.wait_for_picture();
        assert!(party.has_picture());
    }
}

#[test]
fn the_key_takes_no_picture_away_behind_the_countdown() {
    let folder = two_songs();
    let picture = folder.picture("one.png", [40; 3]);
    let sound_font = folder.sound_font();
    let mut party = Party::start(folder, Some(sound_font), room_at(eve("22:00:00")));
    party.choose_picture(picture);
    party.press(&command("t"));
    party.press(&command("backspace"));
    party.wait_for_picture();
    assert!(party.has_picture());
    party.press(&command("t"));
    party.press(&command("backspace"));
    party.wait_for_picture();
    assert!(!party.has_picture());
}

/// The settings stay on that row below the report.
#[test]
fn the_key_takes_no_picture_away_behind_the_report() {
    let folder = two_songs();
    let picture = folder.picture("one.png", [40; 3]);
    let mut party = Party::new(folder);
    party.choose_picture(picture);
    party.press(&command("r"));
    assert!(party.report_page().is_some());
    party.press(&command("backspace"));
    party.wait_for_picture();
    assert!(party.has_picture());
    party.press("escape");
    party.press(&command("backspace"));
    party.wait_for_picture();
    assert!(!party.has_picture());
}

/// Blue, green and red in a corner without text.
fn corner(party: &mut Party, screen: &mut OffScreenApp) -> [u8; 3] {
    let shown = picture(party, screen);
    let [blue, green, red, _] = *shown.image.pixels().last().unwrap();
    [blue, green, red]
}

#[test]
fn the_picture_is_behind_the_words_and_not_behind_the_lists() {
    // White, as dark as it has to be.
    const DIMMED: [u8; 3] = [0x30; 3];
    let folder = four_songs();
    let white = folder.picture("white.png", [255; 3]);
    let (mut party, mut screen) = drawn_party(folder);
    party.use_sound_font();
    party.add_folder();
    assert_eq!(corner(&mut party, &mut screen), BACKGROUND);
    party.choose_picture(white);
    assert_eq!(corner(&mut party, &mut screen), BACKGROUND);
    party.press("escape");
    assert_eq!(corner(&mut party, &mut screen), BACKGROUND);

    party.sing("Moon");
    assert!(party.is_on_stage());
    assert_eq!(corner(&mut party, &mut screen), DIMMED);
    // Theirs is another colour now, on the same picture.
    party.cx.update(|_, cx| Theme::Sea.show(cx));
    let whole = Bounds::new(Point::default(), size(px(960.), px(600.)));
    let shown = picture(&mut party, &mut screen);
    let bgr = |color: gpui::Rgba| [color.b, color.g, color.r].map(|it| (it * 255.).round() as u8);
    assert!(shown.count(whole, bgr(Theme::Sea.colors().text)) > 0);
    assert_eq!(shown.count(whole, TEXT), 0);
    assert_eq!(corner(&mut party, &mut screen), DIMMED);
    party.cx.update(|_, cx| Theme::Night.show(cx));

    party.end_song_before(&["Star"]);
    assert!(party.sees_break());
    assert_eq!(corner(&mut party, &mut screen), DIMMED);
    party.press("enter");
    party.wait_for("Star");
    party.press(&command("right"));
    party.cx.advance_clock(Duration::from_secs(61));
    assert!(party.is_idle());
    assert_eq!(corner(&mut party, &mut screen), DIMMED);
}

#[test]
fn the_television_has_the_picture_too() {
    let folder = two_songs();
    let white = folder.picture("white.png", [255; 3]);
    let (mut party, mut screen) = drawn_party(folder);
    party.use_sound_font();
    party.add_folder();
    party.move_to_tv();
    party.sing("Moon");
    let television = party.second().unwrap();
    let last = |party: &mut Party, screen: &mut OffScreenApp| {
        party.cx.run_until_parked();
        let image = screen.capture_screenshot(television).unwrap();
        *image.pixels().last().unwrap()
    };
    assert_eq!(last(&mut party, &mut screen)[..3], BACKGROUND);
    // The settings are in the first window, and the song goes on.
    party.choose_picture(white);
    assert_eq!(last(&mut party, &mut screen)[..3], [0x30; 3]);
    party.press(&command("backspace"));
    party.wait_for_picture();
    assert_eq!(last(&mut party, &mut screen)[..3], BACKGROUND);
}
