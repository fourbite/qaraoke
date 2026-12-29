use fastrand::Rng;

use super::*;
use crate::LyricLine;

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// Two lines with three pieces and two: `ข|นม|ใน` and `la |la`.
fn song() -> TappedLyrics {
    TappedLyrics::new(SplitLyrics::new("ขนมใน\nla la"))
}

/// The same with a tap at each of these milliseconds.
fn tapped(times: &[u64]) -> TappedLyrics {
    let mut song = song();
    for time in times {
        assert!(song.tap(ms(*time)), "{time}");
    }
    song
}

/// The times of each line, with `_` for a piece that has none.
fn shown(song: &TappedLyrics) -> String {
    let tap = |tap: &Option<Tap>| tap.map_or_else(|| "_".to_owned(), saved);
    let line = |line| {
        song.times(line)
            .iter()
            .map(tap)
            .collect::<Vec<_>>()
            .join(" ")
    };
    let lines = 0..song.words().lines().len();
    lines.map(line).collect::<Vec<_>>().join(" / ")
}

fn pieces(song: &TappedLyrics, line: usize) -> Vec<&str> {
    song.words().lines()[line].pieces().collect()
}

#[test]
fn each_tap_gives_the_next_piece_its_time() {
    let mut song = song();
    assert_eq!((song.next(), song.is_done()), (Some((0, 0)), false));
    assert!(!song.has_times());
    for (time, next) in [
        (1000, Some((0, 1))),
        (1500, Some((0, 2))),
        (2000, Some((1, 0))),
        (3000, Some((1, 1))),
        (3500, None),
    ] {
        assert!(!song.is_done());
        assert!(song.tap(ms(time)));
        assert!(song.has_times());
        assert_eq!(song.next(), next);
    }
    assert_eq!(shown(&song), "1000 1500 2000 / 3000 3500");
    assert!(song.is_done());
    assert!(!song.tap(ms(4000)));
    assert_eq!(shown(&song), "1000 1500 2000 / 3000 3500");
}

#[test]
fn a_piece_that_is_held_has_an_end() {
    let mut song = tapped(&[1000]);
    assert!(!song.let_go(ms(1299)), "only a tap");
    song.tap(ms(1500));
    assert!(song.let_go(ms(1800)));
    assert!(!song.let_go(ms(1900)), "it is up already");
    song.tap(ms(2000));
    assert!(song.let_go(ms(2900)));
    assert_eq!(shown(&song), "1000 1500-1800 2000-2900 / _ _");
    // The end belongs to the tap.
    assert!(song.undo());
    assert_eq!(shown(&song), "1000 1500-1800 _ / _ _");
    assert!(!song.let_go(ms(9000)));
}

#[test]
fn a_piece_never_lasts_longer_than_until_the_next_one() {
    // The first line again, while the second one has its times already.
    let mut song = tapped(&[1000, 1500, 2000, 3000, 3500]);
    song.go_to_line(0);
    song.tap(ms(1000));
    assert!(!song.let_go(ms(1500)));
    song.tap(ms(1400));
    assert!(song.let_go(ms(1999)));
    // A tap in the middle of the piece before it, and one right at its end.
    let mut other = tapped(&[1000]);
    other.let_go(ms(1500));
    other.tap(ms(1500));
    assert_eq!(shown(&other), "1000 1500 _ / _ _");
    song.tap(ms(1700));
    assert_eq!(shown(&song), "1000 1400 1700 / 3000 3500");
    song.go_to_line(1);
    song.tap(ms(2500));
    song.let_go(ms(2900));
    song.tap(ms(2901));
    assert_eq!(shown(&song), "1000 1400 1700 / 2500-2900 2901");
}

#[test]
fn two_pieces_never_have_the_same_time() {
    let mut song = tapped(&[1000, 1000, 1149]);
    assert_eq!(shown(&song), "1000 1050 1149 / _ _");
    assert!(!song.tap(ms(1148)), "before the last one");
    assert_eq!(song.next(), Some((1, 0)));
    song.tap(Duration::from_micros(1_199_900));
    assert_eq!(shown(&song), "1000 1050 1149 / 1199 _");
}

#[test]
fn a_tap_takes_later_times_away_that_are_not_later_any_more() {
    let all = tapped(&[1000, 1500, 2000, 3000, 3500]);
    for (time, expected) in [
        (1000, "1000 1500 2000 / 3000 3500"),
        (1450, "1450 1500 2000 / 3000 3500"),
        (1451, "1451 _ 2000 / 3000 3500"),
        (2990, "2990 _ _ / _ 3500"),
        (9000, "9000 _ _ / _ _"),
    ] {
        let mut song = all.clone();
        song.go_to_line(0);
        song.tap(ms(time));
        assert_eq!(shown(&song), expected);
        song.undo();
        assert_eq!(shown(&song), shown(&all));
    }
}

#[test]
fn going_back_takes_the_times_of_a_line() {
    let mut song = tapped(&[1000, 1500, 2000, 3000]);
    let mut step = |expected: &str, next| {
        assert!(song.go_back().is_some());
        assert_eq!((shown(&song).as_str(), song.next()), (expected, Some(next)));
    };
    step("1000 1500 2000 / _ _", (1, 0));
    step("_ _ _ / _ _", (0, 0));
    assert_eq!(song.go_back(), None);

    // From the end, and at the start of the first line when that has times.
    let mut song = tapped(&[1000, 1500, 2000, 9000, 9500]);
    assert_eq!(song.go_back(), Some(ms(6000)), "before its own time");
    assert_eq!(shown(&song), "1000 1500 2000 / _ _");
    song.go_to_line(0);
    assert_eq!(song.go_back(), Some(ms(0)));
    assert_eq!(shown(&song), "_ _ _ / _ _");
    song.undo();
    song.undo();
    assert_eq!(
        (shown(&song).as_str(), song.next()),
        ("1000 1500 2000 / 9000 9500", None)
    );
}

/// Whoever chose a line sees that one, and must not lose the one before it.
#[test]
fn going_back_on_a_line_that_was_chosen_takes_that_line() {
    let all = tapped(&[1000, 1500, 2000, 9000, 9500]);
    let mut song = all.clone();
    song.go_to_line(1);
    assert_eq!(song.go_back(), Some(ms(6000)), "before its own time");
    assert_eq!(shown(&song), "1000 1500 2000 / _ _");
    assert_eq!(song.next(), Some((1, 0)));
    // It is still the one that was chosen, and has nothing left.
    assert_eq!(song.go_back(), None);
    assert!(song.undo());
    assert_eq!((shown(&song), song.next()), (shown(&all), Some((1, 0))));
    song.go_back();
    assert_eq!(shown(&song), "1000 1500 2000 / _ _");

    // From the first tap on, it is a line like any other.
    song.tap(ms(9000));
    assert_eq!(song.go_back(), Some(ms(6000)));
    assert_eq!(shown(&song), "1000 1500 2000 / _ _");
    assert!(song.go_back().is_some());
    assert_eq!(shown(&song), "_ _ _ / _ _");

    // So is the one after it, which nobody chose.
    let mut song = all.clone();
    song.go_to_line(0);
    for time in [1000, 1500, 2000] {
        song.tap(ms(time));
    }
    song.go_back();
    assert_eq!(shown(&song), "_ _ _ / 9000 9500");

    // Another split goes on at the first piece without a time.
    let mut song = tapped(&[1000, 1500, 2000]);
    song.go_to_line(0);
    song.toggle_split(1, 1);
    assert_eq!(song.next(), Some((1, 0)));
    song.go_back();
    assert_eq!(shown(&song), "_ _ _ / _ _ _");
}

#[test]
fn the_song_starts_a_little_before_the_next_piece() {
    let mut song = song();
    assert_eq!(song.start(), ms(0));
    song.tap(ms(2000));
    assert_eq!(song.start(), ms(0));
    song.tap(ms(5000));
    song.tap(ms(6000));
    assert_eq!(song.start(), ms(3000), "after the piece before it");
    song.tap(ms(20_000));
    song.go_to_line(1);
    assert_eq!(song.start(), ms(17_000), "at its own time");
    song.go_to_line(0);
    assert_eq!(song.start(), ms(0));
    song.go_to_line(9);
    assert_eq!(song.next(), Some((1, 0)));
    song.tap(ms(20_000));
    song.tap(ms(21_000));
    assert_eq!((song.next(), song.start()), (None, ms(18_000)));
}

#[test]
fn a_split_changes_only_the_pieces_next_to_it() {
    let mut song = tapped(&[1000, 1500, 2000]);
    song.let_go(ms(2500));
    let at = "ขนม".len();
    assert!(song.toggle_split(0, at));
    assert_eq!(pieces(&song, 0), ["ข", "นมใน"]);
    assert_eq!(shown(&song), "1000 1500-2500 / _ _");
    assert_eq!(song.next(), Some((1, 0)));
    assert!(song.toggle_split(0, at));
    assert_eq!(pieces(&song, 0), ["ข", "นม", "ใน"]);
    assert_eq!(shown(&song), "1000 1500-2500 _ / _ _");
    assert_eq!(song.next(), Some((0, 2)));

    for (line, at) in [(0, 1), (0, 0), (2, 3)] {
        assert!(!song.toggle_split(line, at), "{line} {at}");
    }
    song.undo();
    song.undo();
    assert_eq!(shown(&song), "1000 1500 2000-2500 / _ _");
}

#[test]
fn other_words_have_no_times_and_the_same_words_keep_them() {
    let mut song = tapped(&[1000]);
    assert!(!song.set_words(SplitLyrics::new("ขนมใน\nla la")));
    assert_eq!(shown(&song), "1000 _ _ / _ _");
    assert!(song.set_words(SplitLyrics::new("oh")));
    assert_eq!((shown(&song).as_str(), song.next()), ("_", Some((0, 0))));
    assert!(song.set_words(SplitLyrics::new("")));
    assert_eq!((song.next(), song.start()), (None, ms(0)));
    assert!(!song.tap(ms(1)));
    assert_eq!(song.go_back(), None);
    song.go_to_line(3);
    assert_eq!(song.next(), None);
    song.undo();
    song.undo();
    assert_eq!(shown(&song), "1000 _ _ / _ _");
    assert!(song.undo());
    assert!(!song.undo());
}

#[test]
fn what_is_saved_comes_back() {
    let mut song = tapped(&[1000, 1500]);
    song.let_go(ms(1900));
    let saved = song.to_saved();
    assert_eq!(
        saved,
        "ข\u{1F}นม\u{1F}ใน\nla \u{1F}la\u{1E}1000,1500-1900,\n,"
    );
    let mut again = TappedLyrics::from_saved(&saved);
    assert_eq!(again.words().lines(), song.words().lines());
    assert_eq!((shown(&again), again.next()), (shown(&song), song.next()));
    assert!(!again.undo());
    // It goes on at the first piece without a time, wherever that is.
    song.go_to_line(1);
    song.tap(ms(3000));
    assert_eq!(
        TappedLyrics::from_saved(&song.to_saved()).next(),
        Some((0, 2))
    );
    let done = tapped(&[1000, 1500, 2000, 3000, 3500]);
    assert!(TappedLyrics::from_saved(&done.to_saved()).is_done());
}

#[test]
fn a_damaged_text_gives_only_times_that_fit() {
    for (times, expected) in [
        ("", "_ _ _ / _ _"),
        ("1000", "1000 _ _ / _ _"),
        ("1,x,-5\n7,8,9,10\n11", "_ _ _ / _ 8"),
        ("1000,1049,1050\n1100,1150", "1000 _ 1050 / 1100 1150"),
        ("2000,1000,3000\n,", "_ 1000 3000 / _ _"),
        (
            "1000-1299,2000-2300,3000-4000\n4000,",
            "1000 2000-2300 3000 / 4000 _",
        ),
        (
            "18446744073709551615-18446744073709551615",
            "18446744073709551615 _ _ / _ _",
        ),
    ] {
        let text = format!("ข\u{1F}นม\u{1F}ใน\nla \u{1F}la\u{1E}{times}");
        assert_eq!(shown(&TappedLyrics::from_saved(&text)), expected, "{times}");
    }
    assert_eq!(shown(&TappedLyrics::from_saved("la \u{1F}la")), "_ _");
    assert!(TappedLyrics::from_saved("").words().lines().is_empty());
}

/// Whatever somebody does, each piece is later than the one before, and undoing all of it leads back to the start.
#[test]
fn random_steps_keep_the_order_and_can_all_be_undone() {
    for case in 0..500 {
        let mut random = Rng::with_seed(case);
        let mut song = song();
        let mut states = vec![shown(&song)];
        for _ in 0..40 {
            let at = ms(random.u64(..5000));
            let has_changed = match random.u8(..8) {
                0 => song.go_back().is_some(),
                1 => {
                    song.go_to_line(random.usize(..3));
                    false
                }
                2 => {
                    let line = random.usize(..2);
                    let places: Vec<_> = song.words().lines()[line].places().collect();
                    song.toggle_split(line, random.choice(places).unwrap())
                }
                _ => {
                    let has_changed = song.tap(at);
                    song.let_go(at + ms(random.u64(..1000)));
                    has_changed
                }
            };
            if has_changed {
                states.push(shown(&song));
            }
            check(&song, case);
        }
        while let Some(state) = states.pop() {
            assert_eq!(shown(&song), state, "case {case}");
            assert_eq!(song.undo(), !states.is_empty(), "case {case}");
        }
    }
}

fn check(song: &TappedLyrics, case: u64) {
    let lines = song.words().lines();
    let mut last = None;
    for (number, line) in lines.iter().enumerate() {
        assert_eq!(
            song.times(number).len(),
            line.pieces().count(),
            "case {case}"
        );
        for tap in song.times(number).iter().flatten() {
            if let Some(Tap { start, end }) = last.replace(*tap) {
                assert!(start + APART <= tap.start, "case {case}");
                assert!(end.is_none_or(|end| end < tap.start), "case {case}");
            }
        }
        // They make a line of a song.
        let pieces = song.times(number).iter().zip(line.pieces());
        let timed = pieces.filter_map(|(tap, piece)| Some(((*tap)?.start, piece)));
        LyricLine::new(timed);
    }
    let again = TappedLyrics::from_saved(&song.to_saved());
    assert_eq!(shown(&again), shown(song), "case {case}");
}
