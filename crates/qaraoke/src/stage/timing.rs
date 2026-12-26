//! Which line is sung at a moment, and when the singer is counted in.

use std::time::Duration;

use qaraoke_song::LyricLine;

/// The next line takes over this long before it is sung, or halfway through a shorter gap.
const LEAD: Duration = Duration::from_secs(1);

/// This long without words, and the singer needs counting in again.
const LONG_BREAK: Duration = Duration::from_secs(5);

/// The singer is counted in with one dot for each of the last seconds.
const COUNT_IN: Duration = Duration::from_secs(3);

#[derive(Debug, PartialEq, Eq)]
pub struct Moment {
    /// The line that is sung, or that comes next. After the last word, still the last line.
    pub line: usize,
    /// Seconds left before that line starts, while the singer is counted in. Otherwise 0.
    pub dots: u32,
}

/// What the stage shows at `position`. Gives `None` when there are no lines.
///
/// It depends on the position alone, so going back in a song needs nothing special.
pub fn moment(lines: &[LyricLine], position: Duration) -> Option<Moment> {
    let last = lines.len().checked_sub(1)?;
    let line = (0..last)
        .find(|&line| position < takes_over(&lines[line], &lines[line + 1]))
        .unwrap_or(last);

    let counted_in = line == 0 || is_long_break(&lines[line - 1], &lines[line]);
    let left = lines[line].first_start().saturating_sub(position);
    let dots = if counted_in && left <= COUNT_IN {
        left.as_secs_f32().ceil() as u32
    } else {
        0
    };
    Some(Moment { line, dots })
}

/// When `next` moves up. This is timed from `next` and not from the end of `line`, because songs do
/// not say how long the last word is held.
fn takes_over(line: &LyricLine, next: &LyricLine) -> Duration {
    let gap = gap(line, next);
    let lead = if is_long_break(line, next) {
        COUNT_IN
    } else {
        LEAD.min(gap / 2)
    };
    line.last_start() + gap - lead
}

fn is_long_break(line: &LyricLine, next: &LyricLine) -> bool {
    gap(line, next) >= LONG_BREAK
}

fn gap(line: &LyricLine, next: &LyricLine) -> Duration {
    next.first_start().saturating_sub(line.last_start())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    /// Two characters, sung at these milliseconds.
    fn line(first: u64, last: u64) -> LyricLine {
        LyricLine::new([(ms(first), "ก"), (ms(last), "ข")]).unwrap()
    }

    fn line_at(lines: &[LyricLine], at: u64) -> Option<usize> {
        moment(lines, ms(at)).map(|moment| moment.line)
    }

    fn dots_at(lines: &[LyricLine], at: u64) -> u32 {
        moment(lines, ms(at)).unwrap().dots
    }

    #[test]
    fn the_next_line_takes_over_halfway_through_a_short_gap() {
        let lines = [line(1000, 2000), line(2600, 3000)];
        assert_eq!(line_at(&lines, 0), Some(0));
        assert_eq!(line_at(&lines, 2299), Some(0));
        assert_eq!(line_at(&lines, 2300), Some(1));
    }

    #[test]
    fn a_held_last_word_stays_until_a_second_before_the_next_line() {
        let lines = [line(1000, 2000), line(6000, 6500)];
        assert_eq!(line_at(&lines, 4999), Some(0));
        assert_eq!(line_at(&lines, 5000), Some(1));
    }

    #[test]
    fn after_a_long_break_the_line_comes_with_the_count_in() {
        let lines = [line(1000, 2000), line(20_000, 21_000)];
        assert_eq!(line_at(&lines, 16_999), Some(0));
        assert_eq!(
            moment(&lines, ms(17_000)),
            Some(Moment { line: 1, dots: 3 })
        );
    }

    #[test]
    fn the_last_line_stays() {
        let lines = [line(1000, 2000), line(3000, 4000)];
        assert_eq!(line_at(&lines, 600_000), Some(1));
    }

    #[test]
    fn lines_out_of_order_still_end() {
        let lines = [line(5000, 6000), line(1000, 2000), line(7000, 8000)];
        assert_eq!(line_at(&lines, 5999), Some(0));
        // The second line is over before the first is, so it is left out.
        assert_eq!(line_at(&lines, 6000), Some(2));
    }

    #[test]
    fn a_song_without_lines_has_no_moment() {
        assert_eq!(moment(&[], ms(0)), None);
    }

    #[test]
    fn three_dots_count_in_the_first_line() {
        let lines = [line(4000, 5000)];
        let dots = [999, 1000, 2000, 2001, 3000, 3999, 4000, 4500].map(|at| dots_at(&lines, at));
        assert_eq!(dots, [0, 3, 2, 2, 1, 1, 0, 0]);
    }

    #[test]
    fn a_first_word_right_away_gets_the_dots_there_is_time_for() {
        assert_eq!(dots_at(&[line(1500, 2000)], 0), 2);
        assert_eq!(dots_at(&[line(0, 2000)], 0), 0);
    }

    #[test]
    fn dots_come_back_after_a_long_break_only() {
        let long = [line(0, 1000), line(6000, 7000)];
        assert_eq!(dots_at(&long, 2999), 0);
        assert_eq!(dots_at(&long, 3000), 3);
        let short = [line(0, 1000), line(5999, 7000)];
        assert_eq!(dots_at(&short, 3000), 0);
    }
}
