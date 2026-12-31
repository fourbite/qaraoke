//! Another file is under the path of the one that somebody puts words on.

use qaraoke_song::MusicFile;

use super::{
    own_songs::TIMES,
    taps::{WORDS, add_music, music, with_music},
    *,
};
use crate::tap_page::Step;

const PIECES: [&str; 2] = ["ข|นม|ใน", "la |la"];
const SHORT: u32 = 60_000;
const LONG: u32 = 61_000;

impl Party {
    /// The page with every piece of [`WORDS`] in time.
    fn with_work() -> Self {
        let mut party = Self::with_words(with_music(SHORT), WORDS);
        party.tap_all();
        party
    }

    /// Closes the page and opens it again, with the last file.
    fn come_back(&mut self) {
        self.press(&command("k"));
        assert_eq!(self.step(), None);
        self.open_taps();
        self.wait_until(|party| party.step() != Some(Step::Song));
    }

    fn come_back_with(&mut self, length: u32) {
        add_music(&self.folder, length);
        self.come_back();
    }

    fn says_other_music(&mut self) -> bool {
        self.said().as_deref() == Some(words::OTHER_MUSIC.thai)
    }
}

#[test]
fn each_music_under_a_path_has_work_of_its_own() {
    let mut party = Party::with_work();
    party.come_back();
    assert!(!party.says_other_music());

    // Somebody may only have cut the end, so the words are there to go on with.
    for _ in 0..2 {
        party.come_back_with(LONG);
        assert!(party.says_other_music());
        assert_eq!(party.pieces(), PIECES);
        assert_eq!(party.starts(), TIMES);
    }
    party.press("shift-right");
    assert_eq!(party.starts()[0], 1050);

    party.come_back_with(SHORT);
    assert!(!party.says_other_music());
    assert_eq!(party.starts(), TIMES);
    party.come_back_with(LONG);
    assert!(!party.says_other_music());
    assert_eq!(party.starts()[0], 1050);
    // Without its own words, it has a copy of the others again.
    party.press("escape escape");
    party.press(&command("backspace"));
    assert!(party.pieces().is_empty());
    party.come_back();
    assert!(party.says_other_music());
    assert_eq!(party.starts(), TIMES);
}

/// Until the length was kept with it, the work was all that there was.
#[test]
fn work_from_before_gets_the_length_when_it_is_opened() {
    let mut party = Party::with_work();
    let setting = format!("tapped:{}", music(&party.folder).display());
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        let host = window.read(cx).host.clone();
        let old = "oh \u{1F}la\u{1E}1000,2000-2500";
        host.update(cx, |host, _| host.set_setting(&setting, old));
    });
    for (length, is_other) in [(SHORT, false), (LONG, true), (SHORT, false)] {
        party.come_back_with(length);
        assert_eq!(party.says_other_music(), is_other, "{length}");
        assert_eq!(party.pieces(), ["oh |la"]);
        assert_eq!(party.tapped_times(), [(1000, 0), (2000, 2500)]);
    }
}

#[test]
fn a_file_with_words_of_its_own_shows_those() {
    let mut party = Party::with_work();
    let song = party.folder.songs().join("Sun.kar");
    fs::copy(song, music(&party.folder)).unwrap();
    party.come_back();
    assert!(party.says_other_music());
    assert_eq!(party.pieces(), ["la Sun"]);
    party.come_back_with(SHORT);
    assert!(!party.says_other_music());
    assert_eq!(party.pieces(), PIECES);
}

/// The words belong to the music that somebody heard with them.
#[test]
fn a_song_is_saved_with_its_music_when_the_file_was_replaced_meanwhile() {
    for is_gone in [false, true] {
        let mut party = Party::with_work();
        party.press(&command("enter"));
        party.press(&command("enter"));
        assert_eq!(party.step(), Some(Step::Save));
        add_music(&party.folder, LONG);
        if is_gone {
            fs::remove_file(music(&party.folder)).unwrap();
        }
        party.save_as("Wind");
        let new = party.folder.songs().join("Wind.kar");
        let new = MusicFile::open(&new, None).unwrap();
        assert_eq!(new.music.duration(), ms(SHORT.into()));
        party.come_back();
        assert_eq!(party.starts(), TIMES);
    }
}

#[test]
fn a_song_that_is_saved_takes_only_its_own_work_away() {
    for is_changed in [false, true] {
        let mut party = Party::with_work();
        party.come_back_with(LONG);
        if is_changed {
            party.press("shift-right");
        }
        party.press(&command("enter"));
        party.save_as("Wind");
        let new = party.folder.songs().join("Wind.kar");
        assert_eq!(party.has_kept("tapped").as_deref(), new.to_str());

        add_music(&party.folder, SHORT);
        party.come_back();
        assert_eq!(party.starts()[0], if is_changed { 1050 } else { 1000 });
        party.press("escape escape escape");
        party.press(&command("o"));
        let first = music(&party.folder);
        party.give_file(first);
        party.wait_until(|party| party.step() == Some(Step::Check));
        assert!(!party.says_other_music());
        assert_eq!(party.starts(), TIMES);
    }
}
