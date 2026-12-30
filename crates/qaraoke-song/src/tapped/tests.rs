use fastrand::Rng;

use super::*;
use crate::{LyricLine, Music, NewKar, kar, test_files};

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
    assert_eq!(song.start_of((0, 1)), ms(2000));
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
        ("1,x,-5\n7,8,9,10\n11", "1 _ _ / 7 8"),
        ("1000,1049,1050\n1100,1150", "1000 1049 1050 / 1100 1150"),
        ("1000,1000,1050\n1050,1150", "_ 1000 _ / 1050 1150"),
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

#[test]
fn a_piece_moves_by_a_twentieth_of_a_second() {
    let all = tapped(&[1000, 1500, 2000, 3000, 3500]);
    for (place, steps, expected) in [
        ((0, 1), 1, "1000 1550 2000 / 3000 3500"),
        ((0, 1), -2, "1000 1400 2000 / 3000 3500"),
        ((1, 0), -1, "1000 1500 2000 / 2950 3500"),
        ((1, 1), 9, "1000 1500 2000 / 3000 3950"),
        // As far as there is room, also from one line to the next.
        ((0, 1), 99, "1000 1950 2000 / 3000 3500"),
        ((0, 1), -99, "1000 1050 2000 / 3000 3500"),
        ((0, 2), 99, "1000 1500 2950 / 3000 3500"),
        ((0, 0), -99, "0 1500 2000 / 3000 3500"),
    ] {
        let mut song = all.clone();
        song.go_to_line(1);
        assert!(song.move_piece(place, steps));
        assert_eq!(shown(&song), expected);
        assert_eq!(song.next(), Some((1, 0)), "it stays where it is");
        assert!(song.undo());
        assert_eq!(shown(&song), shown(&all));
    }
    let mut song = tapped(&[0, 50, 100]);
    for place in [(0, 0), (0, 1), (1, 0), (0, 3), (2, 0)] {
        assert!(!song.move_piece(place, -1), "{place:?}");
    }
}

/// They can be as near to each other as in the file they come from, and then none of them jumps.
#[test]
fn pieces_that_are_near_to_each_other_move_only_apart() {
    let near = TappedLyrics::from_lines(&lines_of(&[&[(1000, "a"), (1020, "b"), (1040, "c")]]));
    for (piece, steps, expected) in [
        (0, 1, None),
        (1, 1, None),
        (1, -1, None),
        (2, -1, None),
        (0, -1, Some("950 1020 1040")),
        (2, 1, Some("1000 1020 1090")),
    ] {
        let mut song = near.clone();
        assert_eq!(song.move_piece((0, piece), steps), expected.is_some());
        assert_eq!(shown(&song), expected.unwrap_or("1000 1020 1040"));
    }
}

#[test]
fn a_piece_that_moves_is_held_as_long_as_it_can_be() {
    let mut song = tapped(&[1000]);
    song.let_go(ms(1400));
    song.tap(ms(1500));
    song.let_go(ms(1850));
    song.tap(ms(2000));
    // The one before it ends earlier, and this one goes on to its own end.
    song.move_piece((0, 1), -1);
    assert_eq!(shown(&song), "1000-1400 1450-1850 2000 / _ _");
    song.move_piece((0, 1), -1);
    assert_eq!(shown(&song), "1000 1400-1850 2000 / _ _");
    song.move_piece((0, 1), 3);
    assert_eq!(shown(&song), "1000 1550-1850 2000 / _ _");
    song.move_piece((0, 1), 1);
    assert_eq!(shown(&song), "1000 1600 2000 / _ _");
}

#[test]
fn it_knows_which_piece_is_sung() {
    let mut song = tapped(&[1000, 1500, 2000, 3000]);
    for (at, place) in [
        (999, None),
        (1000, Some((0, 0))),
        (1999, Some((0, 1))),
        (2999, Some((0, 2))),
        (9000, Some((1, 0))),
    ] {
        assert_eq!(song.piece_at(ms(at)), place, "{at}");
    }
    song.go_to_line(0);
    song.go_back();
    assert_eq!(song.piece_at(ms(2000)), None);
}

/// The pieces of the first line with `|` between them, and all times.
fn line_and_times(song: &TappedLyrics) -> (String, String) {
    (pieces(song, 0).join("|"), shown(song))
}

#[test]
fn a_word_that_is_changed_leaves_the_others_as_they_are() {
    for (words, times, text, line, expected) in [
        // A wrong letter, at each end and in the middle.
        (
            "one two three",
            3,
            "ona two three",
            "ona |two |three",
            "1000 2000 3000",
        ),
        (
            "one two three",
            3,
            "one too three",
            "one |too |three",
            "1000 2000 3000",
        ),
        (
            "one two three",
            3,
            "one two tree",
            "one |two |tree",
            "1000 2000 3000",
        ),
        // A word more.
        ("one two", 2, "oh one two", "oh |one |two", "_ 1000 2000"),
        ("one two", 2, "one oh two", "one |oh |two", "1000 _ 2000"),
        ("one two", 2, "one two oh", "one |two |oh", "1000 2000 _"),
        ("la la", 2, "la la la", "la |la |la", "1000 2000 _"),
        // A word less.
        ("one two three", 3, "two three", "two |three", "2000 3000"),
        ("one two three", 3, "one three", "one |three", "1000 3000"),
        ("one two three", 3, "one two", "one |two", "1000 2000"),
        ("la la", 2, "la", "la", "1000"),
        // Another number of pieces: the first one is still where it was.
        (
            "one two three",
            3,
            "one kara-oke three",
            "one |kara|oke |three",
            "1000 2000 _ 3000",
        ),
        ("one two three", 3, "four", "four", "1000"),
        ("one two three", 3, "four five", "four |five", "1000 _"),
        (
            "one two three",
            3,
            "four five three",
            "four |five |three",
            "1000 2000 3000",
        ),
        // Thai has no spaces, and a letter can be the start of a longer syllable.
        ("ขนมใน", 3, "ขนมไทย", "ข|นม|ไทย", "1000 2000 3000"),
        ("ขนมใน", 3, "ขนม", "ข|นม", "1000 2000"),
        ("ก/ขา", 2, "กางขา", "กาง|ขา", "1000 2000"),
        ("ก/ขา", 2, "กิขา", "กิ|ขา", "1000 2000"),
        // A sign that is shown stays, although typing it again would split there.
        (
            "uh--huh two",
            3,
            "uh-huh too",
            "uh-|huh |too",
            "1000 2000 3000",
        ),
    ] {
        let mut song = TappedLyrics::new(SplitLyrics::new(words));
        for number in 1..=times {
            assert!(song.tap(ms(number * 1000)));
        }
        let before = line_and_times(&song);
        assert!(song.change_line(0, text), "{text}");
        assert_eq!(line_and_times(&song), (line.into(), expected.into()));
        assert!(song.undo());
        assert_eq!(line_and_times(&song), before);
    }
}

#[test]
fn a_changed_line_keeps_the_splits_that_somebody_made() {
    let mut song = tapped(&[1000, 1500, 2000, 3000, 3500]);
    song.toggle_split(1, 1);
    song.tap(ms(3200));
    assert_eq!(shown(&song), "1000 1500 2000 / 3000 3200 3500");
    assert!(song.change_line(1, "la lo"));
    assert_eq!(pieces(&song, 1), ["l", "a ", "lo"]);
    assert_eq!(shown(&song), "1000 1500 2000 / 3000 3200 3500");
    assert!(song.is_done());

    assert!(song.change_line(1, "la la lo"));
    assert_eq!(
        song.next(),
        Some((1, 2)),
        "the new piece waits for its time"
    );
    for (line, text) in [
        (1, "la la lo"),
        (1, " la la\u{200B} lo "),
        (1, " \n"),
        (2, "la"),
    ] {
        assert!(!song.change_line(line, text), "{text:?}");
    }
    // It is one line, whatever is in the text.
    assert!(song.change_line(1, "oh\nno"));
    assert_eq!(pieces(&song, 1), ["oh ", "no"]);
}

#[test]
fn other_words_keep_the_times_of_the_lines_that_are_the_same() {
    let all = "1000 1500 2000 / 3000 3500";
    for (words, expected) in [
        ("ขนมใน\nla la", all),
        ("ขนมใน\noh\nla la", "1000 1500 2000 / _ / 3000 3500"),
        ("oh\nขนมใน\nla la", "_ / 1000 1500 2000 / 3000 3500"),
        ("ขนมใน\nla la\nla la", "1000 1500 2000 / 3000 3500 / _ _"),
        ("la la", "3000 3500"),
        ("ขนมใน", "1000 1500 2000"),
        ("ขนมใน\nla lo", "1000 1500 2000 / _ _"),
        ("oh\nno", "_ / _"),
    ] {
        let mut song = tapped(&[1000, 1500, 2000, 3000, 3500]);
        assert_eq!(song.set_words(SplitLyrics::new(words)), expected != all);
        assert_eq!(shown(&song), expected, "{words}");
    }
    // Splits of somebody are part of a line.
    let mut song = tapped(&[1000, 1500, 2000]);
    song.toggle_split(0, "ข".len());
    song.set_words(SplitLyrics::new("ขนมใน\noh"));
    assert_eq!(pieces(&song, 0), ["ขนม", "ใน"]);
    assert_eq!(shown(&song), "1000 2000 / _");
}

/// The lines of a song file, from the pieces of each with their milliseconds.
fn lines_of(lines: &[&[(u64, &str)]]) -> Vec<LyricLine> {
    let line = |line: &&[(u64, &str)]| {
        LyricLine::new(line.iter().map(|(at, text)| (ms(*at), *text))).unwrap()
    };
    lines.iter().map(line).collect()
}

fn read_back(lines: &[&[(u64, &str)]]) -> (Vec<String>, String) {
    let song = TappedLyrics::from_lines(&lines_of(lines));
    let texts = 0..song.words().lines().len();
    let texts = texts.map(|line| pieces(&song, line).join("|"));
    (texts.collect(), shown(&song))
}

#[test]
fn words_with_times_are_the_lines_of_a_song() {
    let mut song = tapped(&[1000, 1500, 2000]);
    assert_eq!(song.to_lines(), None, "some have no time");
    song.tap(ms(3000));
    song.let_go(ms(3400));
    song.tap(ms(3500));
    song.let_go(ms(4000));
    // The end of a piece is where the space after it is. Without one, there is no place for it.
    let expected = lines_of(&[
        &[(1000, "ข"), (1500, "นม"), (2000, "ใน")],
        &[(3000, "la"), (3400, " "), (3500, "la")],
    ]);
    assert_eq!(song.to_lines(), Some(expected.clone()));
    let again = TappedLyrics::from_lines(&expected);
    assert_eq!(again.words().lines(), song.words().lines());
    assert_eq!(shown(&again), "1000 1500 2000 / 3000-3400 3500");
    assert!(again.is_done());
    assert_eq!(TappedLyrics::new(SplitLyrics::new("")).to_lines(), None);
}

#[test]
fn the_lines_of_any_song_can_be_corrected() {
    // Spaces in front of a syllable, as some files have them, and signs that no piece can start with.
    let (texts, times) = read_back(&[&[(1000, "one"), (1500, " two"), (2000, " /x"), (2100, "/")]]);
    assert_eq!(
        (&texts[0][..], &times[..]),
        ("one |two /|x/", "1000 1500 2000")
    );
    let (texts, times) = read_back(&[&[(1000, "@one")], &[(1500, "/")]]);
    assert_eq!(
        (texts, &times[..]),
        (vec!["@one".to_owned(), "/".to_owned()], "1000 / 1500")
    );
    // Near times stay as they are. In one line, two with the same time are one piece, and a line gets its own.
    let (texts, times) = read_back(&[
        &[(1000, "a"), (1000, "b"), (1001, "c"), (1030, "d")],
        &[(1030, "e"), (1031, "f"), (1032, "g")],
    ]);
    assert_eq!(texts, ["ab|c|d", "ef|g"]);
    assert_eq!(times, "1000 1001 1030 / 1031 1032");
    // A pause between two words is no piece that is held.
    let (_, times) = read_back(&[&[(1000, "la"), (1299, " "), (2000, "la")]]);
    assert_eq!(times, "1000 2000");
    // What nobody can see is no piece, and a line of it is no line.
    let (texts, times) = read_back(&[&[(1000, "\u{200B}")], &[(2000, "\u{200B}"), (3000, "la")]]);
    assert_eq!((texts, &times[..]), (vec!["la".to_owned()], "3000"));
    assert!(!TappedLyrics::from_lines(&[]).has_times());
    // A space that comes after something unseen is still the start of the line.
    let (texts, times) = read_back(&[&[(1000, "\u{200B} la "), (2000, "lo")]]);
    assert_eq!(
        (texts, &times[..]),
        (vec!["la |lo".to_owned()], "1000 2000")
    );
}

/// Somebody can make a file with as many syllables in one line as we read. The page opens it while the window waits.
#[test]
fn a_very_long_line_is_opened_soon() {
    const MANY: usize = 256 * 1024;
    let line = LyricLine::new((0..MANY as u64).map(|at| (ms(at), "a")));
    let begin = std::time::Instant::now();
    let song = TappedLyrics::from_lines(&[line.unwrap()]);
    // Looking through the whole line for each of them takes minutes in a test, also on a fast computer.
    assert!(begin.elapsed() < Duration::from_secs(10));
    assert_eq!(song.times(0).len(), MANY);
    assert_eq!(song.times(0)[MANY - 1].unwrap().start, ms(MANY as u64 - 1));
}

/// The times of a file are not whole milliseconds, and saving must not move the words a little each time.
#[test]
fn times_are_rounded_to_the_nearest_millisecond() {
    let line = LyricLine::new([
        (Duration::from_micros(999_600), "la "),
        (Duration::from_micros(1_500_400), "la"),
    ]);
    assert_eq!(
        shown(&TappedLyrics::from_lines(&[line.unwrap()])),
        "1000 1500"
    );
}

/// One tick is no whole number of milliseconds here, and in the second tempo it is longer than one.
#[test]
fn a_song_that_is_saved_again_has_the_same_times() {
    let tempo = |micros: u32| [&[0xFF, 0x51, 3], &micros.to_be_bytes()[1..]].concat();
    for division in [96, 480, 960] {
        let (first, second) = (tempo(500_000), tempo(731_000));
        let end = [0xFF, 0x2F, 0];
        let track: [(u32, &[u8]); 5] = [
            (0, &first),
            (0, &[0x90, 60, 100]),
            (1000, &second),
            (9000, &[0x80, 60, 0]),
            (0, &end),
        ];
        let midi = test_files::file(1, division, &[&track]);
        let music = Music::from_midi(&midi).unwrap();
        for case in 0..50 {
            let mut random = Rng::with_seed(case);
            let mut song = TappedLyrics::new(SplitLyrics::new("ขนม-ใน\nla la la\nขนมใน la"));
            let mut at = 0;
            while song.next().is_some() {
                at += random.u64(50..700);
                song.tap(ms(at));
                song.let_go(ms(at + random.u64(..600)));
            }
            let save = |song: &TappedLyrics| {
                let lyrics = song.to_lines().unwrap();
                let new = NewKar {
                    music: std::path::Path::new(""),
                    title: "a",
                    artist: None,
                    language: None,
                    lyrics: &lyrics,
                };
                new.bytes(&midi, &music, "a").unwrap()
            };
            let open = |bytes: &[u8]| {
                TappedLyrics::from_lines(&kar::read(bytes, None, "a").unwrap().lyrics)
            };
            let bytes = save(&song);
            let again = open(&bytes);
            assert_eq!(
                again.words().lines(),
                song.words().lines(),
                "{division} {case}"
            );
            assert!(again.is_done());
            // The end of a piece that was held just long enough can go, because it moved by a part of a tick.
            let starts = |song: &TappedLyrics| -> Vec<_> {
                let taps = song.now.taps();
                taps.map(|(_, tap)| tap.start).collect()
            };
            assert_eq!(starts(&open(&save(&again))), starts(&again));
            assert!(
                starts(&song)
                    .iter()
                    .zip(starts(&again))
                    .all(|(old, new)| { old.abs_diff(new) <= ms(5) })
            );
            assert_eq!(
                shown(&TappedLyrics::from_saved(&again.to_saved())),
                shown(&again)
            );
        }
    }
}
