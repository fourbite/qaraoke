//! The score after a song: who gets one, where it shows, and what is kept of it.

use super::{
    displays::TV,
    microphone::{party_in, party_with_microphone, room},
    summary::short_songs,
    *,
};
use crate::microphones::Permission;

/// The pitch of every note of [`tune`], in Hz.
pub(super) const RIGHT: f32 = 261.63;

/// The words and the notes of the song begin here, one each half second.
const START: u64 = 3000;
const END: u64 = 9000;

/// A song with a melody, others without one, and Rest, which is too long for a test.
pub(super) fn tunes() -> Folder {
    let folder = short_songs();
    add_tune(&folder, "Tune", &[(1, 60)]);
    folder
}

/// A song that plays these pitches on these channels, all with the same words.
fn add_tune(folder: &Folder, title: &str, channels: &[(u8, u8)]) {
    let text = |text: String| [&[0xFF, 1, text.len() as u8], text.as_bytes()].concat();
    let mut events = vec![(0, text(format!("@T{title}"))), (0, vec![0x99, 38, 60])];
    events.push((100, vec![0x89, 38, 0]));
    for start in (START as u32..END as u32).step_by(500) {
        events.push((start, text("/la".to_owned())));
        for (channel, pitch) in channels {
            events.push((start, vec![0x8F + channel, *pitch, 100]));
            events.push((start + 450, vec![0x7F + channel, *pitch, 0]));
        }
    }
    let mut events: Vec<_> = events.iter().map(|(at, event)| (*at, &event[..])).collect();
    events.push((END as u32, &[0xFF, 0x2F, 0]));
    fs::write(
        folder.songs().join(title).with_extension("kar"),
        midi(&events),
    )
    .unwrap();
}

impl Party {
    pub(super) fn score_page(&mut self) -> Option<Vec<String>> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let (page, _) = window.read(cx).score_page.as_ref()?;
            Some(page.read(cx).lines(cx))
        })
    }

    /// Sings along with this tone, or stays silent, until the song is over.
    pub(super) fn sing_along(&mut self, title: &str, tone: Option<f32>) {
        self.sing(title);
        self.sing_on(tone);
    }

    fn sing_on(&mut self, tone: Option<f32>) {
        while self.position() < ms(START) {
            self.play(ms(100));
        }
        self.desk(|desk| desk.tone = tone);
        while self.song_on().is_some() {
            assert_eq!(self.score_page(), None, "somebody sings");
            self.play(ms(50));
        }
        self.desk(|desk| desk.tone = None);
    }

    /// The scores in the history.
    fn kept_scores(self) -> Vec<Option<u8>> {
        let mut scores = Vec::new();
        drop_party(self, |folder| {
            let database = rusqlite::Connection::open(folder.0.join("data/library.db")).unwrap();
            let mut rows = database.prepare("SELECT score FROM history").unwrap();
            let rows = rows.query_map([], |row| row.get(0)).unwrap();
            scores = rows.map(rusqlite::Result::unwrap).collect();
        });
        scores
    }
}

fn perfect() -> [String; 4] {
    let score = "100".to_owned();
    let sentence = words::about_score(100);
    let texts = [sentence, words::EXPERIMENTAL, words::SCORE_DEPENDS];
    let [sentence, experimental, depends] = texts.map(|text| text.thai.to_owned());
    [score, sentence, experimental, depends]
}

#[test]
fn the_score_has_the_first_five_seconds_of_the_break() {
    let mut party = party_with_microphone(tunes());
    party.sing("Tune");
    party.add_to_queue(&["Rest"]);
    party.press("escape escape");
    party.sing_on(Some(RIGHT));
    assert!(party.sees_break());
    let shown = party.score_page().unwrap();
    assert_eq!(shown[..4], perfect());
    assert_eq!(shown[4], "เพลงต่อไป Rest  เริ่มใน 10 วินาที");
    party.play(ms(2000));
    assert_eq!(
        party.score_page().unwrap()[4],
        "เพลงต่อไป Rest  เริ่มใน 8 วินาที"
    );
    party.play(ms(2800));
    assert!(party.score_page().is_some());
    party.play(ms(300));
    assert_eq!(party.score_page(), None);
    assert!(party.sees_break(), "the break counts on");
    party.play(ms(4500));
    assert!(party.song_on().is_none());
    party.play(ms(500));
    party.wait_for("Rest");
    // Nobody has a name, so nothing is kept.
    assert_eq!(party.kept_scores(), [None]);
}

#[test]
fn the_score_says_who_sings_next() {
    let mut party = party_with_microphone(tunes());
    party.hand_over_to("Aek");
    party.sing("Tune");
    party.add_to_queue(&["Rest"]);
    party.press("escape escape");
    party.sing_on(Some(RIGHT));
    let next = party.score_page().unwrap().pop();
    assert_eq!(next.as_deref(), Some("ถัดไป Aek Rest  เริ่มใน 10 วินาที"));
}

#[test]
fn a_break_that_waits_or_ends_does_so_under_the_score() {
    let mut party = party_with_microphone(tunes());
    let end_song = |party: &mut Party| {
        party.sing("Tune");
        party.add_to_queue(&["Rest"]);
        party.press("escape escape");
        party.sing_on(Some(RIGHT));
    };
    end_song(&mut party);
    party.press("space");
    assert_eq!(party.score_page().unwrap()[4], "เพลงต่อไป Rest");
    party.play(ms(5200));
    assert_eq!(party.score_page(), None);
    party.play(ms(9000));
    assert!(party.sees_break());
    party.press("enter");
    party.wait_for("Rest");

    party.press("escape tab");
    end_song(&mut party);
    assert!(party.score_page().is_some());
    party.press("enter");
    party.wait_for("Rest");
    assert_eq!(party.score_page(), None);
    assert!(party.is_on_stage());
}

#[test]
fn without_a_next_song_the_score_stands_alone_and_then_the_picker_is_there() {
    let mut party = party_with_microphone(tunes());
    party.sing_along("Tune", Some(RIGHT));
    assert_eq!(party.keys(), Keys::Score);
    assert_eq!(party.score_page().unwrap(), perfect());
    party.cx.run_until_parked_with_frame();
    assert!(party.cx.debug_bounds("score").is_some());
    party.press("tab");
    assert_eq!(party.keys(), Keys::Score);
    party.play(ms(5100));
    assert_eq!((party.keys(), party.score_page()), (Keys::Picker, None));

    for key in ["enter", "space", "escape"] {
        party.sing_along("Tune", Some(RIGHT));
        assert_eq!(party.keys(), Keys::Score);
        party.press(key);
        assert_eq!((party.keys(), party.score_page()), (Keys::Picker, None));
        assert!(party.song_on().is_none(), "{key}");
    }
    party.sing_along("Tune", Some(RIGHT));
    party.cx.simulate_input("s");
    assert_eq!(party.keys(), Keys::Picker);
    assert_eq!(party.searched(), "s");
}

#[test]
fn the_number_is_the_largest_and_everything_has_its_place() {
    let mut party = party_with_microphone(tunes());
    let window = size(px(1280.), px(800.));
    party.cx.simulate_resize(window);
    party.sing("Tune");
    party.add_to_queue(&["Rest"]);
    party.press("escape escape");
    party.sing_on(Some(RIGHT));
    party.cx.run_until_parked_with_frame();
    let names = [
        "score",
        "about score",
        "experimental",
        "score depends",
        "next after score",
    ];
    let parts = names.map(|name| party.cx.debug_bounds(name).unwrap());
    let text_size = theme::text_size(window);
    let line = text_size * theme::LINE_HEIGHT;
    let is_close = |a: Pixels, b: Pixels| assert!((a - b).abs() < px(1.5), "{a} and not {b}");
    // A quarter of the window, with a little room.
    is_close(parts[0].size.height, window.height * 0.3);
    is_close(parts[1].size.height, line * 2.);
    let gap = |place: usize| parts[place + 1].top() - parts[place].bottom();
    is_close(gap(0), px(0.));
    is_close(gap(1), text_size);
    is_close(gap(2), px(0.));
    is_close(gap(3), text_size * 2.);
    for part in parts {
        is_close(part.center().x, window.width / 2.);
        assert!(part.top() > px(0.) && part.bottom() < window.height);
    }
}

/// Nothing should lead there, but then the keys are for what people see.
#[test]
fn without_a_score_and_a_song_the_keys_are_for_the_picker() {
    let mut party = Party::new(tunes());
    let window = party.window.clone();
    party
        .cx
        .update(|_, cx| window.update(cx, |window, _| window.screen = Screen::Stage));
    assert_eq!(party.keys(), Keys::Picker);
}

#[test]
fn whoever_looks_for_a_song_keeps_the_picker() {
    let mut party = party_with_microphone(tunes());
    party.sing("Tune");
    party.press("escape");
    party.sing_on(Some(RIGHT));
    assert_eq!(party.keys(), Keys::Picker);
    party.play(ms(5100));
    assert_eq!((party.keys(), party.score_page()), (Keys::Picker, None));
}

#[test]
fn nobody_who_did_not_sing_the_song_gets_a_score() {
    let mut party = party_with_microphone(tunes());
    party.sing_along("Tune", None);
    assert_eq!(party.score_page(), None);
    assert_eq!(party.keys(), Keys::Picker);
    // Three semitones off.
    party.sing_along("Tune", Some(311.13));
    assert_eq!(party.score_page(), None);
    // There is no guide melody in this one.
    party.sing_through("Moon");
    assert_eq!(party.score_page(), None);

    // Most of the song is over, but it did not come to its end.
    party.sing("Tune");
    party.play(ms(START));
    party.desk(|desk| desk.tone = Some(RIGHT));
    party.play(ms(5000));
    party.press(&command("right"));
    party.wait_until(|party| party.song_on().is_none());
    assert_eq!(party.score_page(), None);
}

/// The rows of the settings with this heading.
fn row_of_score(party: &mut Party) -> String {
    if party.settings().is_none() {
        party.press(&command(","));
    }
    let page = party.settings().unwrap();
    party.cx.read(|cx| {
        let page = page.read(cx);
        let ends = page.ends_of_rows(cx);
        let place = ends.iter().position(|end| end[0] == words::SCORE.thai);
        page.rows(cx)[place.unwrap()].clone()
    })
}

#[test]
fn it_is_off_without_a_microphone_and_can_be_turned_off() {
    let mut party = party_in(tunes(), room(Permission::Given));
    let needs = words::SCORE_NEEDS_MICROPHONE.thai;
    assert_eq!(row_of_score(&mut party), needs);
    party.select_setting(needs);
    let page = party.settings().unwrap();
    let about = party
        .cx
        .read(|cx| page.read(cx).about_selected(cx))
        .unwrap();
    assert!(about.contains(words::SCORE_DEPENDS.thai), "{about}");
    party.press("enter");
    assert_eq!(row_of_score(&mut party), needs);

    // Enter without one was no switch.
    party.choose_microphone("Mic");
    assert_eq!(row_of_score(&mut party), "เปิด");
    // The first row with this text.
    party.select_setting("เปิด");
    party.press("enter");
    assert_eq!(row_of_score(&mut party), "ปิด");
    party.sing_along("Tune", Some(RIGHT));
    assert_eq!(party.score_page(), None);
    drop_party(party, |folder| {
        let mut party = Party::start(folder, None, room(Permission::Given));
        assert_eq!(row_of_score(&mut party), "ปิด");
        party.select_setting("ปิด");
        party.press("enter");
        assert_eq!(row_of_score(&mut party), "เปิด");
        party.use_sound_font();
        party.sing_along("Tune", Some(RIGHT));
        assert!(party.score_page().is_some());
    });
}

#[test]
fn a_singer_with_a_name_keeps_the_best_score_of_the_night() {
    let mut party = party_with_microphone(tunes());
    party.sing_along("Tune", Some(RIGHT));
    let best = |party: &mut Party| {
        let texts = party.look_back();
        let is_best = |text: &String| text.starts_with(words::BEST_SCORES.thai);
        texts.into_iter().find(is_best)
    };
    assert_eq!(best(&mut party), None);
    party.hand_over_to("Aek");
    party.sing_along("Tune", Some(RIGHT));
    party.sing_along("Tune", None);
    assert_eq!(best(&mut party).as_deref(), Some("คะแนนดีที่สุด Aek 100"));
    party.hand_over_to("Malee");
    party.sing_along("Tune", Some(RIGHT));
    let both = "คะแนนดีที่สุด Aek 100 Malee 100";
    assert_eq!(best(&mut party).as_deref(), Some(both));
    assert_eq!(party.kept_scores(), [None, Some(100), None, Some(100)]);
}

#[test]
fn the_score_is_with_the_lyrics_on_the_other_display() {
    let mut party = party_with_microphone(tunes());
    party.move_to_tv();
    party.sing_along("Tune", Some(RIGHT));
    assert_eq!(party.sees("score"), [false, true]);
    assert_eq!(party.keys(), Keys::Picker);
    party.play(ms(5100));
    assert_eq!(party.sees("score"), [false; 2]);
    // The keys can be for the lyrics.
    party.sing("Tune");
    party.go_to_stage();
    party.sing_on(Some(RIGHT));
    assert_eq!(party.keys(), Keys::Score);
    assert_eq!(party.sees("score"), [false, true]);
    party.press_there("enter");
    assert_eq!(party.sees("score"), [false; 2]);
    assert_eq!(party.keys(), Keys::Picker);
    // Without its display, it comes into the first window.
    party.sing_along("Tune", Some(RIGHT));
    assert_eq!(party.keys(), Keys::Picker);
    party.disconnect(TV);
    assert_eq!(party.keys(), Keys::Score);
}

/// Everything that takes the sound from here to there can change while somebody sings.
#[test]
fn another_speaker_and_a_microphone_that_was_away_leave_the_score() {
    let mut party = party_with_microphone(tunes());
    party.sing("Tune");
    party.play(ms(START));
    party.desk(|desk| desk.tone = Some(RIGHT));
    party.play(ms(500));
    party.lose_speaker();
    party.plug_in();
    party.play(ms(2500));
    party.desk(|desk| desk.is_lost = true);
    party.play(ms(300));
    party.sing_on(Some(RIGHT));
    let shown = party.score_page().expect("a score");
    let score: u8 = shown[0].parse().unwrap();
    // Whoever sings when the microphone comes back is taken for music until they rest.
    assert!(score >= 50, "{score}");
}

#[test]
fn the_melody_is_the_channel_that_somebody_chose() {
    let folder = short_songs();
    // An octave is no difference, so the other melody is three semitones away.
    add_tune(&folder, "Tune", &[(1, 60), (2, 63)]);
    let mut party = party_with_microphone(folder);
    let use_channel = |party: &mut Party, number| {
        let window = party.window.clone();
        party.cx.update(|_, cx| {
            let host = window.read(cx).host.clone();
            host.update(cx, |host, cx| {
                host.change_song(|song| song.guide_channel = Some(number), cx)
            })
        });
    };
    for (channel, has_score) in [(2, false), (1, true)] {
        party.sing("Tune");
        use_channel(&mut party, 3 - channel);
        party.play(ms(1000));
        use_channel(&mut party, channel);
        party.sing_on(Some(RIGHT));
        assert_eq!(party.score_page().is_some(), has_score, "{channel}");
    }
}

/// The singer hears the music later than the speaker says, and somebody has told the app.
#[test]
fn the_lyric_timing_is_taken_off() {
    let delay = |ms| crate::player::LyricDelay::new(ms);
    assert_eq!(delay(300).heard(ms(1000)), ms(1300));
    assert_eq!(delay(-300).heard(ms(1000)), ms(700));
    let mut party = party_with_microphone(tunes());
    party.sing("Tune");
    party.play(ms(1000));
    let player = party.player();
    let place = |party: &mut Party, by| {
        let now = party.room.lock().unwrap().now;
        party.cx.update(|_, cx| {
            player.update(cx, |player, cx| {
                player.set_lyric_delay(delay(by), cx);
                player.lyric_place_at(now - ms(100))
            })
        })
    };
    let heard = place(&mut party, 0).unwrap();
    assert_eq!(place(&mut party, 500), Some(heard - ms(500)));
    // It is time of the speaker, in which a slow song does not come as far.
    for _ in 0..5 {
        party.press("shift-left");
    }
    party.play(ms(1000));
    let heard = place(&mut party, 0).unwrap();
    assert_eq!(place(&mut party, 500), Some(heard - ms(375)), "at 75%");
    // While the speaker has the beats of the timing test, and during a pause, there is none.
    place(&mut party, 0);
    party.select_setting("ตามเสียง");
    party.press("enter");
    party.play(ms(300));
    assert_eq!(place(&mut party, 0), None);
    party.press("escape");
    party.play(ms(300));
    assert!(place(&mut party, 0).is_some());
    party.press("space");
    party.play(ms(300));
    assert_eq!(place(&mut party, 0), None);
}
