//! Somebody puts words on a MIDI file, with the keys and a speaker that plays to memory.

use gpui::{ClipboardItem, ClipboardKind, KeyUpEvent};

use super::{
    language::with_and_without_bar,
    new_year::{eve, room_at},
    *,
};
use crate::{player::LyricDelay, tap_page::Step};

pub(super) const WORDS: &str = "ขนมใน\nla la";

/// Music of this many milliseconds without words, beside a folder with two songs.
pub(super) fn with_music(length: u32) -> Folder {
    let folder = two_songs();
    add_music(&folder, length);
    folder
}

pub(super) fn add_music(folder: &Folder, length: u32) {
    let events: [(u32, &[u8]); 3] = [
        (0, &[0x90, 60, 100]),
        (length, &[0x80, 60, 0]),
        (length, &[0xFF, 0x2F, 0]),
    ];
    fs::write(music(folder), midi(&events)).unwrap();
}

pub(super) fn music(folder: &Folder) -> PathBuf {
    folder.0.join("Wind.mid")
}

impl Party {
    pub(super) fn taps<T>(
        &mut self,
        read: impl FnOnce(&mut TapPage, &mut Context<TapPage>) -> T,
    ) -> Option<T> {
        let window = self.window.clone();
        self.cx.update(|_, cx| {
            let page = window.read(cx).taps.clone()?;
            Some(page.update(cx, read))
        })
    }

    pub(super) fn step(&mut self) -> Option<Step> {
        self.taps(|page, _| page.step())
    }

    pub(super) fn open_taps(&mut self) {
        self.press(&command("k"));
    }

    pub(super) fn give_file(&mut self, file: PathBuf) {
        self.cx.platform().simulate_path_prompt_response(|options| {
            assert!(options.files && !options.directories && !options.multiple);
            Some(vec![file])
        });
    }

    fn put_on_clipboard(&mut self, text: &str) {
        let item = ClipboardItem::new_string(text.to_owned());
        self.cx
            .update(|_, cx| cx.write_clipboard(ClipboardKind::Standard, item));
    }

    /// Opens the page with the music and [`WORDS`].
    pub(super) fn open_words(&mut self) {
        self.open_taps();
        self.press("enter");
        let file = music(&self.folder);
        self.give_file(file);
        self.wait_until(|party| party.step() == Some(Step::Words));
        self.put_on_clipboard(WORDS);
        self.press(&command("v"));
    }

    /// The page with the music, these words, and the last step open.
    pub(super) fn with_words(folder: Folder, words: &str) -> Self {
        let mut party = Self::new(folder);
        party.open_words();
        party.put_on_clipboard(words);
        party.press(&command("v"));
        party.press("enter");
        assert_eq!(party.step(), Some(Step::Taps));
        party
    }

    /// The pieces of each line, with `|` between them.
    pub(super) fn pieces(&mut self) -> Vec<String> {
        let read = |page: &mut TapPage, _: &mut Context<TapPage>| {
            let lines = page.work().words().lines().iter();
            lines
                .map(|line| line.pieces().collect::<Vec<_>>().join("|"))
                .collect()
        };
        self.taps(read).unwrap()
    }

    /// The start and the end of each piece in milliseconds, with 0 for what there is not.
    pub(super) fn tapped_times(&mut self) -> Vec<(u128, u128)> {
        let ms = |time: Option<Duration>| time.map_or(0, |time| time.as_millis());
        let read = |page: &mut TapPage, _: &mut Context<TapPage>| {
            let lines = 0..page.work().words().lines().len();
            let taps = lines.flat_map(|line| page.work().times(line).to_vec());
            taps.map(|tap| {
                (
                    ms(tap.map(|tap| tap.start)),
                    ms(tap.and_then(|tap| tap.end)),
                )
            })
            .collect()
        };
        self.taps(read).unwrap()
    }

    pub(super) fn next(&mut self) -> Option<(usize, usize)> {
        self.taps(|page, _| page.work().next()).unwrap()
    }

    pub(super) fn said(&mut self) -> Option<String> {
        self.taps(TapPage::texts).unwrap()[1].clone()
    }

    pub(super) fn page_keys(&mut self) -> Vec<&'static str> {
        self.taps(|page, cx| page.keys(cx)).unwrap()
    }

    fn let_go(&mut self) {
        self.cx.simulate_event(KeyUpEvent {
            keystroke: key("space"),
        });
    }

    /// Puts Space down. [`Party::press`] lets go of a key at once.
    fn hold_space(&mut self) {
        self.cx.simulate_event(KeyDownEvent {
            keystroke: key("space"),
            is_held: false,
            prefer_character_input: false,
        });
    }

    /// Holds Space for this long.
    pub(super) fn tap(&mut self, time: Duration) {
        self.hold_space();
        self.play(time);
        self.let_go();
    }

    /// Plays, and gives every piece of [`WORDS`] its time.
    pub(super) fn tap_all(&mut self) {
        self.press("enter");
        for _ in 0..5 {
            self.play(ms(1000));
            self.tap(ms(0));
        }
    }

    pub(super) fn is_music_on(&mut self) -> bool {
        let player = self.player();
        self.cx.read(|cx| player.read(cx).is_playing())
    }

    fn delay_lyrics(&mut self, millis: i16) {
        let player = self.player();
        self.cx.update(|_, cx| {
            let delay = LyricDelay::new(millis);
            player.update(cx, |player, cx| player.set_lyric_delay(delay, cx));
        });
    }
}

#[test]
fn from_a_midi_file_to_words_in_time() {
    let mut party = Party::new(with_music(60_000));
    party.open_taps();
    assert_eq!(party.step(), Some(Step::Song));
    assert_eq!(party.page_keys(), [words::ENTER_KEY, words::ESCAPE_KEY]);
    party.press("enter");
    let file = music(&party.folder);
    party.give_file(file);
    party.wait_until(|party| party.step() == Some(Step::Words));
    // Without words there is nothing to go on with.
    party.press("enter");
    assert_eq!(party.step(), Some(Step::Words));

    party.put_on_clipboard(WORDS);
    party.press(&command("v"));
    assert_eq!(party.pieces(), ["ข|นม|ใน", "la |la"]);
    party.press("enter");
    assert_eq!(party.step(), Some(Step::Taps));
    assert!(!party.is_music_on(), "nothing plays before somebody asks");
    party.press("space");
    assert_eq!(party.next(), Some((0, 0)));

    party.press("enter");
    party.play(ms(1000));
    party.tap(ms(100));
    party.play(ms(400));
    party.tap(ms(700));
    party.play(ms(300));
    party.tap(ms(100));
    party.play(ms(900));
    party.tap(ms(100));
    party.play(ms(900));
    assert_eq!(party.said(), None);
    party.tap(ms(100));
    assert_eq!(
        party.tapped_times(),
        [(1000, 0), (1500, 2200), (2500, 0), (3500, 0), (4500, 0)]
    );
    assert_eq!(party.said().as_deref(), Some(words::ALL_TAPPED.thai));
    assert!(!party.page_keys().contains(&words::SPACE_KEY));
    // None of it is a song of the party.
    assert_eq!(party.song_on(), None);
    assert!(party.queue().is_empty());
}

#[test]
fn a_key_that_is_held_down_is_one_tap() {
    let mut party = Party::with_words(with_music(60_000), WORDS);
    party.press("enter");
    party.play(ms(1000));
    party.hold("space");
    party.play(ms(500));
    party.hold("tab");
    party.let_go();
    assert_eq!(party.tapped_times()[..2], [(1000, 1500), (0, 0)]);
    party.hold("enter");
    assert!(!party.is_music_on());
}

/// There is no way to take an undo back, so a key that stays down must not go through the work.
#[test]
fn a_key_that_is_held_down_takes_one_step_back() {
    let mut party = Party::with_words(with_music(60_000), WORDS);
    party.tap_all();
    let all = party.tapped_times();
    party.hold("backspace");
    let mut without_last = all.clone();
    without_last[3..].fill((0, 0));
    assert_eq!(party.tapped_times(), without_last);
    party.hold(&command("z"));
    assert_eq!(party.tapped_times(), all);
    party.hold(&command("z"));
    without_last[3] = all[3];
    assert_eq!(party.tapped_times(), without_last);
}

#[test]
fn a_line_that_was_chosen_is_the_one_to_do_again() {
    let mut party = Party::with_words(with_music(60_000), WORDS);
    party.tap_all();
    let all = party.tapped_times();
    party.press("enter up down");
    assert_eq!(party.next(), Some((1, 0)));
    party.press("backspace");
    let times = party.tapped_times();
    assert_eq!((&times[..3], &times[3..]), (&all[..3], &[(0, 0); 2][..]));
    assert_eq!((party.next(), party.is_music_on()), (Some((1, 0)), false));
}

/// The key up goes to the window that is in front by then, or to another app.
#[test]
fn a_window_that_is_left_lets_go_and_pauses() {
    let mut party = Party::with_words(with_music(60_000), WORDS);
    party.cx.update(|window, _| window.activate_window());
    party.press("enter");
    party.play(ms(1000));
    party.hold_space();
    party.play(ms(500));
    party.cx.deactivate_window();
    party.cx.run_until_parked();
    assert!(!party.is_music_on());
    party.cx.update(|window, _| window.activate_window());
    party.press("enter");
    party.play(ms(500));
    party.press("enter");
    assert_eq!(party.tapped_times()[0], (1000, 1500));
}

#[test]
fn a_jump_ends_the_piece_that_is_held() {
    for key in ["right", "left"] {
        let mut party = Party::with_words(with_music(60_000), WORDS);
        party.press("enter");
        party.play(ms(6000));
        party.hold_space();
        party.play(ms(500));
        party.press(key);
        party.play(ms(500));
        party.let_go();
        assert_eq!(party.tapped_times()[0], (6000, 6500), "{key}");
    }
}

/// The library of the folder takes no setting until there is one with the name `room`, which can come together with the
/// ones that were refused before.
fn fill_disk(folder: &Folder) {
    let database = rusqlite::Connection::open(folder.0.join("data/library.db")).unwrap();
    let refuse =
        "CREATE TABLE needs (room TEXT REFERENCES settings (name) DEFERRABLE INITIALLY DEFERRED);
         CREATE TRIGGER full AFTER INSERT ON settings BEGIN INSERT INTO needs VALUES ('room'); END";
    database.execute_batch(refuse).unwrap();
}

#[test]
fn it_says_so_for_as_long_as_the_work_is_not_kept() {
    let not_saved = Some(words::TAPS_NOT_SAVED.thai);
    let party = Party::with_words(with_music(60_000), WORDS);
    drop_party(party, |folder| {
        fill_disk(&folder);
        let sound_font = folder.sound_font();
        let mut party = Party::start(folder, Some(sound_font), Arc::default());
        party.open_taps();
        party.wait_until(|party| party.step() == Some(Step::Words));
        party.wait_until(|party| party.said().as_deref() == not_saved);
        party.press("enter");
        party.tap_all();
        assert!(party.taps(|page, _| page.work().is_done()).unwrap());
        assert_eq!(party.said().as_deref(), not_saved);
        party.press(&command("k"));
        party.open_taps();
        party.wait_until(|party| party.step() == Some(Step::Check));
        assert_eq!(party.said().as_deref(), not_saved, "the trouble is older");

        // Somebody makes room, and touches nothing here.
        let window = party.window.clone();
        party.cx.update(|_, cx| {
            let host = window.read(cx).host.clone();
            host.update(cx, |host, _| host.set_setting("room", "yes"));
        });
        party.wait_until(|party| party.said().is_none());
        let times = party.tapped_times();
        drop_party(party, |folder| {
            let mut party = Party::start(folder, None, Arc::default());
            party.open_taps();
            party.wait_until(|party| party.step() == Some(Step::Check));
            assert_eq!(party.tapped_times(), times);
        });
    });
}

#[test]
fn a_tap_is_a_place_in_the_song_at_half_speed_too() {
    // What is heard is not what was played last, by the timing that is set for this speaker. That is time of the
    // speaker, so at half speed it is half as much of the song.
    for (delay, expected) in [
        (0, [1000, 1500, 2500]),
        (200, [800, 1400, 2300]),
        (-200, [1200, 1600, 2700]),
    ] {
        let mut party = Party::with_words(with_music(60_000), WORDS);
        party.delay_lyrics(delay);
        party.press("enter");
        for _ in 0..3 {
            party.play(ms(1000));
            party.tap(ms(0));
            party.press("tab");
        }
        let starts: Vec<_> = party
            .tapped_times()
            .iter()
            .map(|(start, _)| *start)
            .collect();
        // The speed changes with the next 10 milliseconds of sound.
        let is_near = |(start, wanted): (&u128, &u128)| start.abs_diff(*wanted) <= 20;
        assert!(
            starts.iter().zip(&expected).all(is_near),
            "{delay}: {starts:?}"
        );
    }
}

#[test]
fn it_can_start_from_any_line() {
    let mut party = Party::with_words(with_music(60_000), WORDS);
    party.press("down up up");
    assert_eq!(party.next(), Some((0, 0)));
    // Nothing is heard yet, so there is nowhere to go but to a line.
    party.press("right left down");
    assert_eq!((party.next(), party.is_music_on()), (Some((1, 0)), false));
    party.press("enter");
    party.play(ms(5000));
    party.tap(ms(0));
    assert_eq!(party.tapped_times()[3], (5000, 0));
    // While it plays, the taps say which line it is.
    party.press("up");
    assert_eq!(party.next(), Some((1, 1)));
    party.press("enter up down enter");
    // It starts three seconds before the time from before.
    assert_eq!(party.position(), ms(2000));
    party.press("right");
    assert_eq!(party.position(), ms(7000));
    party.press("left left");
    assert_eq!(party.position(), ms(0));
}

#[test]
fn up_and_down_go_one_line_at_a_time() {
    let mut party = Party::with_words(with_music(60_000), "la\nla\nla\nla");
    for (key, line) in [
        ("down", 1),
        ("down", 2),
        ("up", 1),
        ("down", 2),
        ("down", 3),
        ("down", 3),
    ] {
        party.press(key);
        assert_eq!(party.next(), Some((line, 0)));
    }
    party.press("enter");
    party.play(ms(1000));
    party.tap(ms(0));
    party.press("enter");
    // After the last piece, up goes to the line before the last one.
    party.press("up");
    assert_eq!(party.next(), Some((2, 0)));
}

#[test]
fn half_speed_can_be_chosen_before_the_music_plays() {
    let mut party = Party::with_words(with_music(60_000), WORDS);
    party.press("tab enter");
    party.play(ms(1000));
    assert_eq!(party.position(), ms(500));
    // Paused music stays where it is.
    party.press("enter");
    let place = party.position();
    party.press("right");
    assert_eq!(party.position(), place);
}

#[test]
fn going_back_a_line_takes_its_times_and_plays_it_again() {
    let mut party = Party::with_words(with_music(60_000), WORDS);
    party.press("enter");
    party.play(ms(4000));
    for _ in 0..4 {
        party.tap(ms(1000));
    }
    assert_eq!(party.tapped_times()[3], (7000, 8000));
    party.press("backspace");
    assert_eq!(
        (party.tapped_times()[3], party.next()),
        ((0, 0), Some((1, 0)))
    );
    assert_eq!(party.position(), ms(4000));
    assert!(party.is_music_on());
    party.press("backspace");
    assert_eq!(party.next(), Some((0, 0)));
    assert_eq!(party.position(), ms(1000));

    party.press(&command("z"));
    party.press(&command("z"));
    assert_eq!(party.tapped_times()[3], (7000, 8000));
    // It plays again from there.
    assert_eq!(party.step(), Some(Step::Taps));
    assert!(party.is_music_on());
    assert_eq!(party.position(), ms(4000));
    party.press("enter backspace");
    assert!(!party.is_music_on());
    for _ in 0..9 {
        party.press(&command("z"));
    }
    // Before the words were there, there is nothing to tap.
    assert_eq!(party.step(), Some(Step::Words));
    assert!(party.pieces().is_empty());
}

#[test]
fn closing_in_the_middle_loses_nothing() {
    let mut party = Party::with_words(with_music(60_000), WORDS);
    party.press("enter");
    party.play(ms(1000));
    party.tap(ms(400));
    party.play(ms(100));
    party.tap(ms(0));
    // A step that was taken back is kept too.
    party.play(ms(100));
    party.tap(ms(0));
    party.press(&command("z"));
    let times = party.tapped_times();
    drop_party(party, |folder| {
        let sound_font = folder.sound_font();
        let mut party = Party::start(folder, Some(sound_font), Arc::default());
        assert_eq!(party.step(), None);
        // The file has no time to be read in between.
        let window = party.cx.windows()[0];
        party.cx.dispatch_keystroke(window, key(&command("k")));
        let texts = party.taps(TapPage::texts).unwrap();
        assert_eq!(texts[0].as_deref(), Some(words::OPENING.thai));
        party.wait_until(|party| party.step() == Some(Step::Taps));
        assert_eq!((party.tapped_times(), party.next()), (times, Some((0, 2))));

        // Another file has its own words, and these are still there after it.
        let other = party.folder.0.join("Rain.mid");
        fs::copy(music(&party.folder), &other).unwrap();
        party.press("escape escape");
        party.press(&command("o"));
        party.give_file(other.clone());
        party.wait_until(|party| party.step() == Some(Step::Words));
        assert!(party.pieces().is_empty());
        party.put_on_clipboard("oh");
        party.press(&command("v"));
        party.press("escape");
        party.press(&command("o"));
        let first = music(&party.folder);
        party.give_file(first);
        party.wait_until(|party| party.step() == Some(Step::Taps));
        assert_eq!(party.pieces(), ["ข|นม|ใน", "la |la"]);
        party.press(&command("k"));
        assert_eq!(party.step(), None);
    });
}

#[test]
fn a_split_can_be_changed_before_the_start() {
    let mut party = Party::with_words(with_music(60_000), WORDS);
    party.press("escape space");
    assert_eq!(party.pieces(), ["ขนม|ใน", "la |la"]);
    party.press("space");
    assert_eq!(party.pieces(), ["ข|นม|ใน", "la |la"]);
    party.press("down space");
    assert_eq!(party.pieces()[1], "l|a |la");
    party.press("right right right right space");
    assert_eq!(party.pieces()[1], "l|a |l|a");
    party.press("left left space");
    assert_eq!(party.pieces()[1], "la |l|a");
    party.press(&command("z"));
    party.press(&command("z"));
    party.press(&command("z"));
    assert_eq!(party.pieces()[1], "la |la");
}

#[test]
fn what_is_no_text_for_a_song_changes_nothing() {
    let mut party = Party::with_words(with_music(60_000), WORDS);
    party.press("escape");
    for (text, said) in [
        (" \n", words::NOTHING_COPIED),
        (&"la ".repeat(11_000), words::TOO_MANY_WORDS),
    ] {
        party.put_on_clipboard(text);
        party.press(&command("v"));
        assert_eq!(party.said().as_deref(), Some(said.thai));
        assert_eq!(party.pieces().len(), 2);
    }
    // This much is the most.
    party.put_on_clipboard(&format!("{}la", "la\n".repeat(10_922)));
    party.press(&command("v"));
    assert_eq!((party.said(), party.pieces().len()), (None, 10_923));
    party.press(&command("z"));
    party.press(&command("backspace"));
    assert!(party.pieces().is_empty());
    assert_eq!(party.said(), None);
    party.press(&command("z"));
    assert_eq!(party.pieces().len(), 2);
}

#[test]
fn a_file_that_does_not_open_says_why() {
    let mut party = Party::new(with_music(60_000));
    let broken = party.folder.0.join("broken.mid");
    fs::write(&broken, "no music").unwrap();
    party.open_taps();
    party.press("enter");
    party.give_file(broken);
    party.wait_until(|party| party.said().is_some());
    assert!(party.said().unwrap().contains("ไฟล์ดนตรีเสียหาย"));
    assert_eq!(party.step(), Some(Step::Song));
}

/// Each step has its own keys, and one of another step must not change what nobody sees.
#[test]
fn a_key_of_another_step_does_nothing() {
    let mut party = Party::with_words(with_music(60_000), WORDS);
    party.press("enter");
    party.play(ms(1000));
    party.tap(ms(0));
    let before = (party.pieces(), party.tapped_times());
    let others = |keys: &[&str]| keys.iter().map(|key| command(key)).collect::<Vec<_>>();

    party.put_on_clipboard("oh");
    party.press(&others(&["v", "o", "backspace"]).join(" "));
    assert!(!party.cx.platform().did_prompt_for_paths());
    assert_eq!(party.step(), Some(Step::Taps));
    party.press("escape backspace tab");
    party.press(&command("o"));
    assert!(!party.cx.platform().did_prompt_for_paths());
    assert_eq!(party.step(), Some(Step::Words));
    party.press("escape up down left right space tab backspace");
    party.press(&others(&["v", "z", "backspace"]).join(" "));
    assert_eq!(party.step(), Some(Step::Song));
    assert_eq!((party.pieces(), party.tapped_times()), before);
    party.press("enter enter");
    assert_eq!(
        party.taps(TapPage::texts).unwrap()[2].as_deref(),
        Some("ความเร็ว 100%  หยุดอยู่ 0:00 / 1:00")
    );
}

/// It opens from the picker alone, and only while nobody sings.
#[test]
fn nobody_who_sings_is_disturbed() {
    let mut party = Party::new(with_music(60_000));
    party.sing("Moon");
    party.press("escape");
    party.open_taps();
    assert_eq!(party.step(), None);
    party.press("escape escape");
    assert!(party.is_on_stage());
    party.open_taps();
    assert_eq!(party.step(), None);
    assert_eq!(party.song_on().as_deref(), Some("Moon"));

    let mut party = Party::new(with_music(60_000));
    party.end_song_before(&["Sun"]);
    party.press("escape");
    party.open_taps();
    assert_eq!(party.step(), None, "a break counts");
}

#[test]
fn the_page_keeps_wrong_keys_and_the_clock_away() {
    let mut party = Party::with_words(with_music(200_000), WORDS);
    party.press("enter");
    party.cx.simulate_input("ab");
    party.press(&command("right"));
    assert_eq!(party.step(), Some(Step::Taps));
    assert_eq!(party.searched(), "");
    party.play(ms(70_000));
    assert_eq!(party.step(), Some(Step::Taps));
    assert!(!party.is_idle());
    assert!(party.is_music_on());

    // Another page on top lets the music wait.
    for page in [command(","), command("r"), command("shift-s")] {
        party.press(&page);
        assert!(!party.is_music_on(), "{page}");
        party.press(&page);
        party.press("enter");
        assert!(party.is_music_on(), "{page}");
    }
    party.press("escape");
    assert!(!party.is_music_on());
    party.press("escape escape");
    assert_eq!(party.step(), None);
}

#[test]
fn the_music_stands_still_at_its_end() {
    let mut party = Party::with_words(with_music(2000), WORDS);
    party.press("enter");
    party.play(ms(1500));
    party.hold_space();
    party.play(ms(1500));
    party.let_go();
    assert!(!party.is_music_on());
    assert_eq!(party.step(), Some(Step::Taps));
    assert_eq!(party.tapped_times()[0], (1500, 2000));
    party.press("enter");
    assert!(party.is_music_on());
    assert_eq!(party.position(), ms(0));
    // Nothing of it was sung.
    let window = party.window.clone();
    assert!(
        !party
            .cx
            .read(|cx| window.read(cx).host.read(cx).has_history())
    );
}

#[test]
fn the_music_waits_for_a_speaker() {
    let mut party = Party::with_words(with_music(60_000), WORDS);
    party.press("enter");
    party.play(ms(1000));
    party.room.lock().unwrap().is_lost = true;
    party.room.lock().unwrap().is_unplugged = true;
    party.play(ms(1000));
    assert_eq!(party.said(), Some(words::trouble(Trouble::OutputLost).thai));
    party.press("space");
    assert_eq!(party.next(), Some((0, 0)), "nothing is heard");
    party.room.lock().unwrap().is_unplugged = false;
    party.play(ms(1000));
    assert_eq!(party.said(), None);
    assert!(party.position() > ms(1000));
}

#[test]
fn the_music_starts_when_the_first_speaker_comes() {
    let folder = with_music(60_000);
    let sound_font = folder.sound_font();
    let room = Arc::new(Mutex::new(Room {
        is_unplugged: true,
        ..Room::default()
    }));
    let mut party = Party::start(folder, Some(sound_font), room);
    party.wait_until(|party| party.notice().is_some());
    party.open_words();
    party.press("enter enter");
    party.play(ms(1000));
    assert_eq!(party.said(), Some(words::trouble(Trouble::OutputLost).thai));
    party.room.lock().unwrap().is_unplugged = false;
    party.play(ms(2000));
    assert_eq!(party.said(), None);
    assert!(party.is_music_on() && party.position() > ms(500));
}

/// Its name could not be kept, so the work would be lost. Other systems have no such names.
#[cfg(target_os = "linux")]
#[test]
fn a_file_whose_name_is_no_text_is_refused() {
    use std::os::unix::ffi::OsStrExt;
    let mut party = Party::new(with_music(60_000));
    let odd = std::ffi::OsStr::from_bytes(b"\xFF.mid");
    let odd = party.folder.0.join(odd);
    fs::copy(music(&party.folder), &odd).unwrap();
    party.open_taps();
    party.press("enter");
    party.give_file(odd);
    party.wait_until(|party| party.said().is_some());
    assert_eq!(party.said().as_deref(), Some(&*words::reason("name").thai));
    assert_eq!(party.step(), Some(Step::Song));
}

#[test]
fn the_new_year_holds_the_music() {
    let folder = with_music(60_000);
    let sound_font = folder.sound_font();
    let mut party = Party::start(folder, Some(sound_font), room_at(eve("23:59:40")));
    party.open_words();
    party.press("enter enter");
    party.play(ms(11_000));
    assert!(party.is_held());
    let place = party.position();
    party.press("space enter backspace escape");
    party.press(&command("k"));
    party.play(ms(1000));
    assert_eq!((party.next(), party.position()), (Some((0, 0)), place));
}

#[test]
fn the_new_year_does_not_let_words_go() {
    let folder = with_music(60_000);
    let sound_font = folder.sound_font();
    let mut party = Party::start(folder, Some(sound_font), room_at(eve("23:59:40")));
    party.open_words();
    party.play(ms(11_000));
    assert!(party.is_held());
    party.press(&command("backspace"));
    assert_eq!(party.pieces().len(), 2);
}

#[test]
fn a_song_that_starts_closes_the_page() {
    let mut party = Party::with_words(with_music(60_000), WORDS);
    party.press("enter");
    let (window, song) = (party.window.clone(), party.folder.songs().join("Moon.kar"));
    party.cx.update(|_, cx| {
        let host = window.read(cx).host.clone();
        host.update(cx, |host, cx| host.sing(&song, cx));
    });
    party.wait_for("Moon");
    assert_eq!(party.step(), None);
    assert!(party.is_music_on());
}

#[test]
fn the_keys_work_in_the_window_of_the_television() {
    let folder = with_music(60_000);
    let mut party = Party::with_words(folder, WORDS);
    party.press(&command("k"));
    party.move_to_tv();
    party.open_taps();
    party.wait_until(|party| party.step() == Some(Step::Words));
    let second = party.second().unwrap();
    for name in ["enter", "enter"] {
        party.cx.dispatch_keystroke(second, key(name));
    }
    party.play(ms(500));
    party.cx.simulate_input("a");
    party.cx.dispatch_keystroke(second, key("space"));
    party.play(ms(10));
    assert_eq!(
        (party.tapped_times()[0], party.next()),
        ((500, 0), Some((0, 1)))
    );

    let bring_to_front = |party: &mut Party, front: AnyWindowHandle| {
        TestAppContext::update(&party.cx, |cx| {
            let activate = |_, window: &mut Window, _: &mut App| window.activate_window();
            front.update(cx, activate).unwrap();
        });
        party.cx.run_until_parked();
    };
    bring_to_front(&mut party, second);
    party.cx.dispatch_keystroke(second, key("enter"));
    party.cx.dispatch_keystroke(second, key("enter"));
    assert!(party.is_music_on());
    let first = party.cx.windows()[0];
    bring_to_front(&mut party, first);
    assert!(!party.is_music_on());
}

/// The page with words, drawn at the smallest size of the window.
pub(super) fn drawn_taps(language: Language) -> (Party, OffScreenApp) {
    let room = Arc::new(Mutex::new(Room {
        language,
        ..Room::default()
    }));
    let (mut party, screen) = drawn_party_in(with_music(60_000), room);
    party.use_sound_font();
    party.open_words();
    (party, screen)
}

#[test]
fn the_selected_line_shows_the_place_for_a_split() {
    let (mut party, mut screen) = drawn_taps(Language::Thai);
    let mut place = |party: &mut Party| {
        picture(party, &mut screen);
        party.cx.debug_bounds("place").unwrap()
    };
    let row = |party: &mut Party, name| party.cx.debug_bounds(name).unwrap();
    let first = place(&mut party);
    assert!(row(&mut party, "line 0").contains(&first.center()));
    // Behind the first letter, and then behind the next one.
    assert!(first.left() < px(60.), "{first:?}");
    assert!(first.size.width < px(5.), "{first:?}");
    let steps = row(&mut party, "steps");
    let list = row(&mut party, "line 0").top() - steps.bottom();
    assert!(list > px(5.) && list < px(20.), "{list:?}");
    party.press("right");
    let second = place(&mut party);
    assert!(second.left() > first.left() + px(5.), "{second:?}");
    assert!(second.left() < first.left() + px(40.), "{second:?}");
    party.press("down");
    let below = place(&mut party);
    assert!(row(&mut party, "line 1").contains(&below.center()));

    let line = row(&mut party, "line 0").center();
    party.cx.simulate_click(line, Modifiers::none());
    assert_eq!(place(&mut party).left(), first.left());
    let shown = picture(&mut party, &mut screen);
    let (selected, other) = (row(&mut party, "line 0"), row(&mut party, "line 1"));
    assert!(shown.count(selected, ACCENT) > shown.count(selected, BACKGROUND));
    assert_eq!(shown.count(other, ACCENT), 0);
    assert!(shown.count(other, TEXT) > 0 && shown.count(other, MUTED) > 0);
}

/// However long the line is, and also when it is all one piece.
#[test]
fn the_place_for_a_split_stays_in_sight() {
    let (mut party, mut screen) = drawn_taps(Language::English);
    let one_piece = "la".repeat(200);
    for words in ["la ".repeat(200), one_piece] {
        party.put_on_clipboard(&words);
        party.press(&command("v"));
        let mut place = |party: &mut Party| {
            picture(party, &mut screen);
            party.cx.debug_bounds("place").unwrap()
        };
        let first = place(&mut party);
        for _ in 0..300 {
            party.press("right");
        }
        // What is behind it can be seen too.
        let far = place(&mut party);
        assert!(far.left() > px(500.) && far.right() < px(930.), "{far:?}");
        for _ in 0..200 {
            party.press("left");
        }
        let near = place(&mut party);
        assert!(near.left() > px(30.) && near.right() < px(500.), "{near:?}");
        for _ in 0..100 {
            party.press("left");
        }
        assert_eq!(place(&mut party), first);
    }
}

/// What is tapped has the sung colour, and only the next piece has a line below it.
#[test]
fn the_next_piece_is_underlined() {
    let (mut party, mut screen) = drawn_taps(Language::Thai);
    party.press("enter");
    let lyrics = Bounds::new(gpui::point(px(0.), px(80.)), size(px(960.), px(400.)));
    let shown = picture(&mut party, &mut screen);
    let rows = |shown: &Picture, color| -> Vec<(usize, usize, usize)> {
        let rows = shown.places(lyrics, color).into_iter().enumerate();
        rows.filter_map(|(row, places)| Some((row, *places.first()?, *places.last()?)))
            .collect()
    };
    let (mark, text) = (rows(&shown, ACCENT), rows(&shown, TEXT));
    let left = |rows: &[(usize, usize, usize)]| rows.iter().map(|row| row.1).min().unwrap();
    let right = |rows: &[(usize, usize, usize)]| rows.iter().map(|row| row.2).max().unwrap();
    // Below all letters of the line, and as wide as the first of them.
    assert!(mark[0].0 > text[text.len() - 1].0);
    assert!((2..=12).contains(&mark.len()), "{mark:?}");
    assert!(left(&mark).abs_diff(left(&text)) <= 12, "{mark:?}");
    let width = right(&mark) - left(&mark);
    let line = right(&text) - left(&text);
    assert!(width > line / 10 && width < line / 2, "{width} of {line}");
    // It ends with the row, whose middle is the one of the part above the keys.
    let row = 480. * 0.12 * theme::LINE_HEIGHT;
    let end = (480. + row) / 2. - 80.;
    let last = (mark[mark.len() - 1].0 + 1) as f32 / shown.scale;
    assert!((last - end).abs() <= 1.5, "{last} and {end}");
    // The line after it is there too.
    let next = rows(&shown, MUTED);
    assert!(next[0].0 > mark[mark.len() - 1].0);

    party.press("enter");
    party.play(ms(1000));
    party.tap(ms(0));
    let shown = picture(&mut party, &mut screen);
    let tapped = rows(&shown, ACCENT);
    let below = &tapped[tapped.len() - mark.len()..];
    assert!(tapped.len() > mark.len() * 2, "the first letter is sung");
    assert!(left(below) >= right(&mark), "the next one is marked");
    assert!(left(&rows(&shown, TEXT)) > left(&text));

    for _ in 0..4 {
        party.play(ms(500));
        party.tap(ms(0));
    }
    // The last line is all sung, and nothing is left to mark or to come.
    let shown = picture(&mut party, &mut screen);
    assert!(!rows(&shown, ACCENT).is_empty());
    assert_eq!(rows(&shown, TEXT), []);
    assert_eq!(rows(&shown, MUTED), []);
}

/// As on the stage, although only two lines are shaped at a time here.
#[test]
fn the_words_have_one_size_from_the_first_line_to_the_last() {
    let (mut party, mut screen) = drawn_taps(Language::English);
    let short = "la\nla\nla";
    // How wide and how high the line with the next piece is.
    let mut line_size = |party: &mut Party| {
        let lyrics = Bounds::new(gpui::point(px(0.), px(80.)), size(px(960.), px(400.)));
        let shown = picture(party, &mut screen);
        let rows = shown.places(lyrics, TEXT);
        let rows = rows.iter().filter(|places| !places.is_empty());
        let edges = rows
            .clone()
            .flat_map(|places| [places[0], places[places.len() - 1]]);
        let (left, right) = (edges.clone().min().unwrap(), edges.max().unwrap());
        (right - left, rows.count())
    };
    party.put_on_clipboard(short);
    party.press(&command("v"));
    party.press("enter");
    let large = line_size(&mut party);

    party.press("escape");
    party.put_on_clipboard(&format!("{short}\n{}", "la ".repeat(18)));
    party.press(&command("v"));
    party.press("enter");
    let far_from_the_long_one = line_size(&mut party);
    assert!(far_from_the_long_one.1 < large.1, "all of it is smaller");
    party.press("down down");
    assert_eq!(line_size(&mut party), far_from_the_long_one);

    // The size follows the words that come back, and the window.
    party.press(&command("z"));
    assert_eq!(party.step(), Some(Step::Taps));
    assert_eq!(line_size(&mut party), large);
    party.cx.simulate_resize(size(px(960.), px(700.)));
    assert!(line_size(&mut party).1 > large.1);
}

#[test]
fn every_key_of_the_page_is_said_and_none_is_cut_off() {
    use words::{
        ADD_FOLDER_KEY, ARROW_KEYS, BACKSPACE_KEY, CHANGE_LINE_KEY, ENTER_KEY, ESCAPE_KEY,
        PASTE_KEY, REMOVE_KEY, SPACE_KEY, TAB_KEY, UNDO_KEY, UP_DOWN_KEYS,
    };
    for (language, has_bar) in with_and_without_bar() {
        let (mut party, mut screen) = drawn_taps(language);
        if has_bar {
            party.draw_title_bar();
        }
        let mut check = |party: &mut Party, step: usize, expected: &[&str]| {
            assert_eq!(party.page_keys(), expected);
            let shown = picture(party, &mut screen);
            for key in expected {
                let name: &'static str = format!("hint {key}").leak();
                let hint = party.cx.debug_bounds(name).unwrap();
                assert!(hint.left() >= px(0.) && hint.right() <= px(960.), "{name}");
                assert!(hint.bottom() <= px(600.), "{name}: {hint:?}");
                let foot = party.cx.debug_bounds("foot").unwrap();
                assert!(hint.top() >= foot.top() + px(5.), "{name}");
                assert!(foot.bottom() - hint.bottom() < px(50.), "{name}");
            }
            for number in 0..3 {
                let name = ["step 0", "step 1", "step 2"][number];
                let name = party.cx.debug_bounds(name).unwrap();
                let is_on = shown.count(name, TEXT) > 0;
                assert_eq!(is_on, number == step, "{number}");
                assert_eq!(shown.count(name, MUTED) > 0, !is_on, "{number}");
            }
        };
        let words = [
            ENTER_KEY,
            UP_DOWN_KEYS,
            ARROW_KEYS,
            SPACE_KEY,
            CHANGE_LINE_KEY,
            PASTE_KEY,
            REMOVE_KEY,
            UNDO_KEY,
            ESCAPE_KEY,
        ];
        check(&mut party, 1, &words);
        party.press("escape");
        check(&mut party, 0, &[ENTER_KEY, ADD_FOLDER_KEY, ESCAPE_KEY]);
        party.press("enter enter");
        let still = [
            ENTER_KEY,
            UP_DOWN_KEYS,
            BACKSPACE_KEY,
            TAB_KEY,
            UNDO_KEY,
            ESCAPE_KEY,
        ];
        check(&mut party, 2, &still);
        party.press("enter");
        let playing = [
            SPACE_KEY,
            ENTER_KEY,
            BACKSPACE_KEY,
            ARROW_KEYS,
            TAB_KEY,
            UNDO_KEY,
            ESCAPE_KEY,
        ];
        check(&mut party, 2, &playing);
        party.press("escape");
        assert!(party.cx.debug_bounds("invitation").is_none());
        party.press(&command("backspace"));
        check(&mut party, 1, &[PASTE_KEY, UNDO_KEY, ESCAPE_KEY]);
        // Larger than the keys, because it is what to do next.
        let invitation = party.cx.debug_bounds("invitation").unwrap();
        assert!(invitation.size.height > px(40.), "{invitation:?}");
        let foot = party.cx.debug_bounds("foot").unwrap();
        let hint = party.cx.debug_bounds("hint Esc").unwrap();
        assert!(hint.top() - foot.top() < px(15.), "{foot:?}");
    }
}

#[test]
fn the_page_says_what_comes_next_and_where_the_music_is() {
    let mut party = Party::new(with_music(60_000));
    let texts = |party: &mut Party| party.taps(TapPage::texts).unwrap();
    party.open_taps();
    let [middle, said, music_text] = texts(&mut party);
    assert_eq!(middle.as_deref(), Some(words::CHOOSE_MUSIC.thai));
    assert_eq!((said, music_text), (None, None));
    party.press("enter");
    let file = music(&party.folder);
    party.give_file(file);
    party.wait_until(|party| party.step() == Some(Step::Words));
    assert_eq!(
        texts(&mut party)[0].as_deref(),
        Some(words::PASTE_WORDS.thai)
    );
    party.press("escape");
    assert_eq!(texts(&mut party)[0].as_deref(), Some("Wind"));
    party.press("enter");
    party.put_on_clipboard(WORDS);
    party.press(&command("v"));
    party.press("enter tab");
    let where_it_is = |party: &mut Party| texts(party)[2].clone().unwrap();
    assert_eq!(where_it_is(&mut party), "ความเร็ว 50%  หยุดอยู่ 0:00 / 1:00");
    party.press("enter tab");
    party.play(ms(5000));
    assert_eq!(where_it_is(&mut party), "ความเร็ว 100%  0:05 / 1:00");
}

/// Whoever has only files without words has no song in the list.
#[test]
fn the_picker_says_the_key_without_any_song() {
    let (mut party, mut screen) = drawn_party_in(Folder::new(), Arc::default());
    let name: &'static str = format!("hint {}", words::PUT_WORDS_KEY).leak();
    picture(&mut party, &mut screen);
    assert!(party.cx.debug_bounds(name).is_none(), "there is no sound");
    party.use_sound_font();
    party.play(ms(100));
    party.wait_until(|party| {
        let player = party.player();
        party.cx.read(|cx| player.read(cx).trouble().is_none())
    });
    picture(&mut party, &mut screen);
    assert!(party.cx.debug_bounds(name).is_some());
}
