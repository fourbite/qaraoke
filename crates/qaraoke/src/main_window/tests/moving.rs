//! The picture that moves with the instruments, from its row in the settings to the stage.

use std::future::pending;

use qaraoke_engine::Instruments;

use super::{background::said, *};
use crate::{
    background::Refusal, player::LyricDelay, settings_page::BACKGROUND as BACKGROUND_SETTING,
};

const DRUM: &[u8] = &[0x99, 38, 127];

impl Party {
    /// Comes back to the window, with a system that answers like this.
    fn ask_for_motion(&mut self, answer: fn(&App) -> Task<bool>) {
        let window = self.window.clone();
        self.cx.update(|_, cx| {
            window.update(cx, |window, _| window.system.reduces_motion = answer);
        });
        self.cx.deactivate_window();
        self.cx.update(|window, _| window.activate_window());
        self.cx.run_until_parked();
    }

    fn moves(&mut self) -> bool {
        self.cx.read(Background::moves)
    }

    pub(super) fn turn_moving_on(&mut self) {
        let text = if self.has_picture() {
            words::YOUR_PICTURE
        } else {
            words::NO_FILE
        };
        self.select_setting(text.thai);
        self.press("right");
        assert!(self.moves());
    }

    fn kept_background(&mut self) -> Option<String> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let host = window.read(cx).host.read(cx);
            host.setting(BACKGROUND_SETTING).map(str::to_owned)
        })
    }

    fn play_to(&mut self, place: Duration) {
        let rest = place - self.position();
        self.play(rest);
    }

    fn drums(&mut self) -> f32 {
        let player = self.player();
        let strengths = |cx: &mut App| player.update(cx, |player, _| player.strengths());
        self.cx.update(|_, cx| strengths(cx).of(Instruments::Drums))
    }

    fn set_lyric_delay(&mut self, millis: i16) {
        let player = self.player();
        self.cx.update(|_, cx| {
            player.update(cx, |player, cx| {
                player.set_lyric_delay(LyricDelay::new(millis), cx);
            });
        });
    }
}

/// Two hits of the drums, at 2 and at 10 seconds.
fn drum_song() -> Folder {
    let folder = two_songs();
    let title = [&[0xFF, 1, 6][..], b"@TBeat"].concat();
    let words = [&[0xFF, 1, 3][..], b"/la"].concat();
    let events: [(u32, &[u8]); 8] = [
        (0, &title),
        (500, &words),
        (2000, DRUM),
        (2100, &[0x89, 38, 0]),
        (10_000, DRUM),
        (10_100, &[0x89, 38, 0]),
        (60_000, &[0x80, 60, 0]),
        (60_000, &[0xFF, 0x2F, 0]),
    ];
    fs::write(folder.songs().join("Beat.kar"), midi(&events)).unwrap();
    folder
}

#[test]
fn it_is_off_until_somebody_turns_it_on_and_is_kept() {
    let mut party = Party::new(two_songs());
    assert!(!party.moves());
    assert_eq!(party.kept_background(), None);
    party.turn_moving_on();
    assert_eq!(party.selected_setting().as_deref(), Some("ขยับตามเพลง"));
    drop_party(party, |folder| {
        let mut party = Party::new(folder);
        assert!(party.moves());
        party.select_setting("ขยับตามเพลง");
        party.press("left");
        assert!(!party.moves());
        assert_eq!(party.selected_setting().as_deref(), Some("ยังไม่ได้เลือก"));
        drop_party(party, |folder| assert!(!Party::new(folder).moves()));
    });
}

#[test]
fn a_key_that_is_held_down_turns_it_on_or_off_once_and_the_theme_goes_on() {
    let mut party = Party::new(two_songs());
    party.select_setting(words::NO_FILE.thai);
    for marks_repeats in [true, false] {
        for name in ["right", "left"] {
            assert_eq!(
                party.changes_while_held(name, marks_repeats, Party::moves),
                1
            );
            party.let_go_of(name);
        }
    }
    party.press("up");
    for marks_repeats in [true, false] {
        assert_eq!(
            party.changes_while_held("right", marks_repeats, Party::theme),
            12
        );
        party.let_go_of("right");
    }
}

/// Enter opens a file and the arrow keys do something else, so the row names both, whatever is on.
#[test]
fn its_row_says_that_the_arrow_keys_change_it_and_that_a_file_can_be_chosen() {
    let mut party = Party::new(two_songs());
    party.turn_moving_on();
    for key in ["left", "right"] {
        party.press(key);
        for (language, hint) in [
            (Language::Thai, "Left/Right, เลือกไฟล์"),
            (Language::English, "Left/Right, choose a file"),
        ] {
            party.cx.update(|_, cx| language.show(cx));
            let page = party.settings().unwrap();
            let ends = party.cx.read(|cx| page.read(cx).ends_of_rows(cx));
            let heading = *words::BACKGROUND.of(language);
            let row = ends.iter().find(|[start, _]| start == heading);
            assert_eq!(row.unwrap()[1], hint);
        }
    }
}

#[test]
fn the_picture_of_ones_own_waits_behind_it() {
    let folder = two_songs();
    let picture = folder.picture("one.png", [40; 3]);
    let mut party = Party::new(folder);
    party.choose_picture(picture);
    party.turn_moving_on();
    assert!(!party.has_picture());
    // Nobody sees that picture, so the key does not take it away.
    party.press(&command("backspace"));
    party.wait_for_picture();
    assert!(party.folder.kept_picture().exists());
    drop_party(party, |folder| {
        let mut party = Party::new(folder);
        party.wait_for_picture();
        // The file from last time was read, and that was no choice.
        assert!(party.moves());
        party.select_setting("ขยับตามเพลง");
        party.press("right");
        assert!(party.has_picture());
        assert_eq!(party.selected_setting().as_deref(), Some("ภาพของคุณ"));
    });
}

#[test]
fn a_file_takes_its_place_only_when_it_opens() {
    let folder = two_songs();
    let good = folder.picture("good.png", [40; 3]);
    let broken = folder.0.join("broken.png");
    fs::write(&broken, "not a picture").unwrap();
    let mut party = Party::new(folder);
    party.turn_moving_on();
    party.press("enter");
    party.choose_file(broken);
    party.wait_for_picture();
    assert!(party.moves());
    assert_eq!(party.kept_background().as_deref(), Some(MOVING));
    assert_eq!(party.settings_said(), said(Refusal::Broken));

    party.press("enter");
    party.choose_file(good);
    party.wait_for_picture();
    assert!(!party.moves() && party.has_picture());
    assert_eq!(party.kept_background().as_deref(), Some("still"));
    drop_party(party, |folder| {
        let mut party = Party::new(folder);
        party.wait_for_picture();
        assert!(!party.moves() && party.has_picture());
    });
}

#[test]
fn a_file_takes_its_place_also_when_the_app_ends_right_after_the_choice() {
    for closes_window in [false, true] {
        let folder = two_songs();
        let picture = folder.picture("one.png", [40; 3]);
        let mut party = Party::new(folder);
        party.turn_moving_on();
        let background = party.background();
        party.cx.update(|_, cx| {
            background.update(cx, |background, cx| background.choose(picture, cx));
        });
        drop(background);
        assert!(party.moves());

        let mut party = Party::new(end_app(party, closes_window));
        party.wait_for_picture();
        assert!(!party.moves() && party.has_picture());
    }
}

#[test]
fn it_stays_when_it_was_chosen_after_a_picture_that_is_still_read() {
    let folder = two_songs();
    let picture = folder.picture("one.png", [40; 3]);
    let mut party = Party::new(folder);
    let background = party.background();
    party.cx.update(|_, cx| {
        background.update(cx, |background, cx| {
            background.choose(picture, cx);
            background.set_moving(true, cx);
        });
    });
    party.wait_for_picture();
    assert!(party.moves());
    assert_eq!(party.kept_background().as_deref(), Some(MOVING));
}

#[test]
fn a_hit_is_there_with_the_lyrics() {
    // The test speaker has no delay of its own. A song that is early shows what was made last.
    for (delay, before, strong) in [(0, 1900, 2020), (700, 2600, 2720), (-700, 1900, 2020)] {
        let mut party = Party::new(drum_song());
        party.set_lyric_delay(delay);
        party.sing("Beat");
        party.play_to(ms(before));
        assert_eq!(party.drums(), 0., "{delay}");
        party.play_to(ms(strong));
        assert!(party.drums() > 0.5, "{delay}");
    }
}

#[test]
fn a_song_that_waits_is_silent() {
    let mut party = Party::new(drum_song());
    assert_eq!(party.drums(), 0.);
    party.sing("Beat");
    party.play_to(ms(2020));
    assert!(party.drums() > 0.5);
    let player = party.player();
    party
        .cx
        .update(|_, cx| player.update(cx, Player::toggle_test));
    // The beats of the test are drums too.
    for _ in 0..12 {
        party.play(ms(100));
        assert_eq!(party.drums(), 0.);
    }
}

#[test]
fn the_guide_melody_moves_a_shape_of_its_own() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.play(ms(100));
    let strong = |party: &mut Party| {
        let player = party.player();
        let strengths = party
            .cx
            .update(|_, cx| player.update(cx, |player, _| player.strengths()));
        Instruments::ALL.map(|instruments| strengths.of(instruments) > 0.3)
    };
    assert_eq!(strong(&mut party), [false, false, true, false, false]);
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        let host = window.read(cx).host.clone();
        host.update(cx, |host, cx| {
            host.change_song(|song| song.guide_channel = Some(1), cx);
        });
    });
    party.play(ms(100));
    assert_eq!(strong(&mut party), [false, false, false, false, true]);
}

/// The words of a song in another encoding, or a name that goes, make a new stage while the song goes on.
#[test]
fn a_new_stage_goes_on_with_the_same_picture() {
    let (mut party, mut screen) = drawn_party(drum_song());
    party.use_sound_font();
    party.add_folder();
    party.turn_moving_on();
    party.press("escape");
    party.sing("Beat");
    party.cx.update(|_, cx| cx.set_reduce_motion(false));
    party.play_to(ms(2020));
    party.cx.advance_clock(ms(100));
    let before = picture(&mut party, &mut screen).image;
    let window = party.window.clone();
    party
        .cx
        .update(|_, cx| window.update(cx, |window, cx| window.set_stage(cx)));
    let after = picture(&mut party, &mut screen).image;
    assert!(before.pixels().eq(after.pixels()));
}

#[test]
fn less_motion_is_noticed_when_somebody_comes_back_from_the_settings_of_the_system() {
    let mut party = Party::new(two_songs());
    assert!(party.cx.read(|cx| cx.reduce_motion()));
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        window.update(cx, |window, _| {
            window.system.reduces_motion = |_| Task::ready(false);
        });
    });
    party.cx.deactivate_window();
    party.cx.run_until_parked();
    assert!(party.cx.read(|cx| cx.reduce_motion()));
    party.cx.update(|window, _| window.activate_window());
    party.cx.run_until_parked();
    assert!(!party.cx.read(|cx| cx.reduce_motion()));
}

#[test]
fn a_desktop_that_does_not_answer_holds_nothing_and_a_late_answer_counts_when_it_comes() {
    let mut party = Party::new(two_songs());
    party.ask_for_motion(|cx| cx.background_spawn(pending()));
    assert!(party.cx.read(|cx| cx.reduce_motion()));
    // The next question does not wait for the one before.
    party.ask_for_motion(|cx| {
        let answer = cx.background_executor().timer(ms(100));
        cx.background_spawn(async move {
            answer.await;
            false
        })
    });
    assert!(party.cx.read(|cx| cx.reduce_motion()));
    party.cx.advance_clock(ms(100));
    party.cx.run_until_parked();
    assert!(!party.cx.read(|cx| cx.reduce_motion()));
}
