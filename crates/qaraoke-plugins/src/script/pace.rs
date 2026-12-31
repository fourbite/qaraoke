//! Lets the scripts draw less on a computer that cannot keep up with them, so that the lyrics stay smooth.

use std::time::Duration;

/// A frame that comes later than this after the one before is a slow one.
const SLOW: Duration = Duration::from_millis(45);
/// No screen is quicker than this, so it is the same frame again.
const SAME: Duration = Duration::from_millis(2);
/// So many in a row, and there is less to draw.
const SLOW_ONES: u32 = 3;
/// Who draws no more than this of the usual is not what makes a computer slow.
const LITTLE: f32 = 0.02;
/// How long all goes well before there is more to draw again, or how long nothing is tried after less did not help. It gets
/// twice as long each time.
const PATIENCE: Duration = Duration::from_secs(5);
const MOST_PATIENCE: Duration = Duration::from_secs(160);

pub struct Pace {
    room: f32,
    /// How many slow frames came in a row, and how long they took together.
    slow: (u32, Duration),
    last: Option<Duration>,
    /// How long the slow frames took before there was less to draw, and how much there was.
    before: Option<(Duration, f32)>,
    /// When the last thing was tried, or the last slow frame came.
    since: Duration,
    /// Less to draw did not help, so something else makes the computer slow.
    is_other: bool,
    patience: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            room: 1.,
            slow: (0, Duration::ZERO),
            last: None,
            before: None,
            since: Duration::ZERO,
            is_other: false,
            patience: PATIENCE,
        }
    }
}

impl Pace {
    /// Comes with each frame, in real time. `used` is what the last frame took of the usual, from 0 to 1. Gives how much of that
    /// the scripts may draw now. While nothing moves, frames come when they like, and say nothing.
    pub fn follow(&mut self, now: Duration, is_moving: bool, used: f32) -> f32 {
        let gap = self.last.map(|last| now.saturating_sub(last));
        if is_moving && gap.is_some_and(|gap| gap < SAME) {
            return self.room;
        }
        self.last = is_moving.then_some(now);
        let has_waited = now.saturating_sub(self.since) >= self.patience;
        if let Some(gap) = gap.filter(|gap| *gap > SLOW) {
            if !self.is_other {
                self.since = now;
                self.count(gap, used);
            } else if has_waited {
                // What the scripts draw can have changed since, so it looks for the right amount from above. This frame still had
                // the old one.
                (self.is_other, self.before, self.since) = (false, None, now);
                self.room = (self.room * 2.).min(1.);
            }
        } else {
            self.slow = (0, Duration::ZERO);
            // untested: when there is room for all, there is nothing to give back
            if has_waited && self.room < 1. {
                self.room = (self.room * 2.).min(1.);
                (self.before, self.since) = (None, now);
            }
        }
        self.room
    }

    fn count(&mut self, gap: Duration, used: f32) {
        self.slow = (self.slow.0 + 1, self.slow.1 + gap);
        if self.slow.0 == SLOW_ONES {
            self.change(self.slow.1, used);
        }
    }

    /// Less to draw, or as much as before when that did not make the frames a tenth shorter.
    fn change(&mut self, time: Duration, used: f32) {
        self.slow = (0, Duration::ZERO);
        self.patience = (self.patience * 2).min(MOST_PATIENCE);
        match self.before {
            Some((before, room)) if time * 10 > before * 9 => {
                (self.before, self.room, self.is_other) = (None, room, true);
            }
            _ if used <= LITTLE => self.is_other = true,
            _ => {
                self.before = Some((time, self.room));
                self.room = used.min(self.room) / 2.;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A computer whose frames take so many ms without scripts, and so many more with all that they want.
    struct Computer {
        pace: Pace,
        now: Duration,
        room: f32,
        /// What the scripts want of the usual.
        wants: f32,
        own: f32,
        scripts: f32,
    }

    impl Computer {
        fn new(own: f32, scripts: f32, wants: f32) -> Self {
            Self {
                pace: Pace::default(),
                now: Duration::ZERO,
                room: 1.,
                wants,
                own,
                scripts,
            }
        }

        /// Gives how much of what they want is drawn after so many frames.
        fn draw(&mut self, frames: usize) -> f32 {
            for _ in 0..frames {
                let used = self.room.min(self.wants);
                let time = self.own + self.scripts * used / self.wants;
                self.now += Duration::from_secs_f32(time / 1000.);
                self.room = self.pace.follow(self.now, true, used);
                // The same frame can be drawn twice.
                let again = self.now + Duration::from_millis(1);
                assert_eq!(self.pace.follow(again, true, used), self.room);
            }
            self.room.min(self.wants) / self.wants
        }

        fn draw_for(&mut self, seconds: u64) -> f32 {
            let end = self.now + Duration::from_secs(seconds);
            let mut part = 1.;
            while self.now < end {
                part = self.draw(1);
            }
            part
        }
    }

    #[test]
    fn a_computer_that_keeps_up_draws_all() {
        assert_eq!(Computer::new(10., 30., 1.).draw(5000), 1.);
        // Two late frames in a row happen.
        let (mut pace, mut now) = (Pace::default(), Duration::ZERO);
        for apart in [100, 100, 16, 100, 100, 16] {
            now += Duration::from_millis(apart);
            assert_eq!(pace.follow(now, true, 1.), 1.);
        }
        // 45 ms are not late yet.
        for _ in 0..10 {
            now += SLOW;
            assert_eq!(pace.follow(now, true, 1.), 1.);
        }
        // Nobody waits for the frames of a pause.
        for is_moving in [false, false, false, false, true] {
            now += Duration::from_secs(1);
            assert_eq!(pace.follow(now, is_moving, 1.), 1.);
        }
    }

    #[test]
    fn a_slow_one_draws_less_until_it_keeps_up() {
        for wants in [1., 0.2] {
            let mut slow = Computer::new(10., 100., wants);
            // The first frame has none before it.
            assert_eq!(slow.draw(3), 1.);
            assert_eq!(slow.draw(1), 0.5);
            assert_eq!(slow.draw(3), 0.25);
            assert_eq!(slow.draw(100), 0.25);
            // Later it tries more, which is too much again.
            assert!(slow.draw_for(25) <= 0.5);
            assert!(slow.draw_for(600) <= 0.5);
        }
        // One that is far too slow for them draws nearly nothing, and does not go back to all of it.
        let mut far_too_slow = Computer::new(10., 5000., 1.);
        for _ in 0..10 {
            assert!(far_too_slow.draw(40) <= LITTLE);
        }
    }

    #[test]
    fn what_is_quick_again_draws_all_again() {
        let mut computer = Computer::new(10., 100., 1.);
        assert_eq!(computer.draw(7), 0.25);
        computer.scripts = 10.;
        assert_eq!(computer.draw_for(19), 0.25);
        assert_eq!(computer.draw_for(2), 0.5);
        assert_eq!(computer.draw_for(20), 1.);
    }

    #[test]
    fn a_computer_that_is_slow_without_them_too_draws_all() {
        let mut computer = Computer::new(80., 2., 1.);
        assert_eq!(computer.draw(4), 0.5);
        assert_eq!(computer.draw(3), 1.);
        // It is tried again seldom, and for a moment only.
        let mut less = 0;
        for _ in 0..10_000 {
            less += usize::from(computer.draw(1) < 1.);
        }
        assert!((3..=30).contains(&less), "{less}");
    }

    /// The frames of an empty stage in 4K without a graphics card take nearly all of the time.
    #[test]
    fn it_goes_back_to_the_last_step_that_helped() {
        let mut computer = Computer::new(42., 27., 1.);
        assert_eq!(computer.draw(4), 0.5);
        assert_eq!(computer.draw(3), 0.25);
        assert_eq!(computer.draw(3), 0.125);
        // That took only 3 ms away.
        assert_eq!(computer.draw(3), 0.25);
        let (mut slow, mut frames) = (0, 0);
        let end = computer.now + Duration::from_secs(600);
        while computer.now < end {
            let part = computer.draw(1);
            (slow, frames) = (slow + usize::from(part > 0.25), frames + 1);
        }
        // It tries more now and then, for a moment.
        assert!((1..=15).contains(&slow), "{slow} of {frames}");
        // When the scripts have less to do, all of it comes back.
        computer.scripts = 2.;
        assert_eq!(computer.draw_for(600), 1.);
    }

    #[test]
    fn who_draws_little_goes_on_with_that() {
        assert_eq!(Computer::new(10., 500., LITTLE).draw(1000), 1.);
    }

    /// Half of the room can be too little for the first large shape, and then nothing is drawn.
    #[test]
    fn it_all_comes_back_when_even_nothing_does_not_help() {
        let (mut pace, mut now) = (Pace::default(), Duration::ZERO);
        let mut room = 1.;
        for _ in 0..7 {
            now += Duration::from_millis(100);
            let used = if room < 1. { 0. } else { 0.25 };
            room = pace.follow(now, true, used);
        }
        assert_eq!(room, 1.);
    }

    #[test]
    fn hours_of_slow_frames_end_nothing() {
        for scripts in [2., 500.] {
            Computer::new(80., scripts, 1.).draw(100_000);
        }
    }
}
