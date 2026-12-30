//! Keeps pictures from flashing, whatever the scripts want.

use std::time::Duration;

use super::light::{CELLS, Grid};

/// The part of the screen that may flash.
const MOST: usize = CELLS / 4;
/// The least time between two moments at which a place gets brighter: twice in a second.
const PAUSE: Duration = Duration::from_millis(500);
/// A smaller difference is no flash. The rules for the web count from a tenth of the light of white on, and the light is only
/// reckoned here.
const NOTICED: f32 = 0.05;

#[derive(Clone, Copy)]
struct Cell {
    /// The darkest since it last got brighter, or the brightest since it last got darker.
    turn: f32,
    rises: bool,
    rose: Option<Duration>,
    /// When it last got brighter too soon after the time before.
    too_soon: Option<Duration>,
}

/// Follows what was shown. Time is real time and not a place in the song, because a flash is as quick as people see it.
#[derive(Default)]
pub struct Guard {
    /// For each of the grids that it gets.
    grids: Vec<[Cell; CELLS]>,
}

impl Guard {
    /// Whether this may be shown now. If not, what was shown before has to stay, and that is always allowed. The grids are
    /// different ways to look at the same picture. A place flashes when it does so in one of them.
    pub fn allows(&mut self, grids: &[Grid], now: Duration) -> bool {
        if self.grids.is_empty() {
            let begin = |light| Cell {
                turn: light,
                rises: false,
                rose: None,
                too_soon: None,
            };
            self.grids = grids.iter().map(|grid| grid.map(begin)).collect();
            return true;
        }
        let mut next = self.grids.clone();
        for (cells, grid) in next.iter_mut().zip(grids) {
            for (cell, light) in cells.iter_mut().zip(grid) {
                cell.follow(*light, now);
            }
        }
        let flashes = |cell: &usize| next.iter().any(|it| recently(it[*cell].too_soon, now));
        let is_allowed = (0..CELLS).filter(flashes).count() <= MOST;
        if is_allowed {
            self.grids = next;
        }
        is_allowed
    }
}

fn recently(time: Option<Duration>, now: Duration) -> bool {
    time.is_some_and(|time| now < time + PAUSE)
}

impl Cell {
    fn follow(&mut self, light: f32, now: Duration) {
        // One that goes on in the same direction moves its turn along.
        self.turn = if self.rises {
            self.turn.max(light)
        } else {
            self.turn.min(light)
        };
        if (light - self.turn).abs() <= NOTICED {
            return;
        }
        self.rises = !self.rises;
        self.turn = light;
        if self.rises {
            if recently(self.rose, now) {
                self.too_soon = Some(now);
            }
            self.rose = Some(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    /// When so many places got brighter in ten seconds, while they want to be bright in every second one of these times.
    fn rises(every: u64, places: usize, bright: f32) -> Vec<u64> {
        let mut guard = Guard::default();
        let (mut was_bright, mut rises) = (false, Vec::new());
        for at in (0..10_000).step_by(10) {
            let is_bright = at / every % 2 == 1;
            let mut light = [0.1; CELLS];
            if is_bright {
                light[..places].fill(bright);
            }
            if guard.allows(&[light], ms(at)) {
                if is_bright && !was_bright {
                    rises.push(at);
                }
                was_bright = is_bright;
            }
        }
        rises
    }

    #[test]
    fn more_than_a_quarter_gets_brighter_twice_in_a_second_at_most() {
        assert_eq!(rises(1000, CELLS, 1.).len(), 5);
        let twice: Vec<_> = (0..20).map(|rise| 250 + rise * 500).collect();
        assert_eq!(rises(250, CELLS, 1.), twice);
        for every in [100, 50, 30, 10] {
            for places in [CELLS, MOST + 1] {
                let rises = rises(every, places, 1.);
                assert!(rises.len() >= 10, "{every}: {rises:?}");
                for pair in rises.windows(2) {
                    assert!(pair[1] - pair[0] >= 500, "{every}: {pair:?}");
                }
            }
        }
    }

    #[test]
    fn a_quarter_may_flash_and_so_may_what_nobody_notices() {
        assert_eq!(rises(50, MOST, 1.).len(), 100);
        assert_eq!(rises(50, CELLS, 0.14).len(), 100);
        assert!(rises(50, CELLS, 0.16).len() <= 20);
    }

    #[test]
    fn two_halves_that_flash_in_turn_count_together() {
        let mut guard = Guard::default();
        let (mut changes, mut last) = (0, 0);
        for step in 0..100 {
            let mut light = [0.; CELLS];
            // Each of them alone would be allowed.
            let half = step % 2 * MOST;
            light[half..half + MOST].fill(1.);
            if guard.allows(&[light], ms(step as u64 * 50)) && last != half {
                (changes, last) = (changes + 1, half);
            }
        }
        assert!(changes < 35, "{changes}");
    }

    #[test]
    fn a_light_that_goes_up_in_small_steps_is_one_rise() {
        let mut guard = Guard::default();
        for step in 0..100 {
            let light = [step as f32 / 100.; CELLS];
            assert!(guard.allows(&[light], ms(step * 10)), "{step}");
        }
    }

    #[test]
    fn small_steps_down_and_up_add_up() {
        let mut guard = Guard::default();
        let mut held = 0;
        for step in 0..200_u64 {
            // From dark to bright and back in 200 ms, 0.04 at a time at the most.
            let part = (step % 40) as f32 / 20.;
            let light = [0.8 * (1. - (part - 1.).abs()); CELLS];
            held += usize::from(!guard.allows(&[light], ms(step * 5)));
        }
        assert!(held > 0);
    }

    #[test]
    fn a_place_that_flashes_in_one_way_to_look_at_it_counts() {
        let mut guard = Guard::default();
        let mut held = 0;
        for step in 0..100 {
            let light = [[0.5; CELLS], [f32::from(step % 2 == 0); CELLS]];
            held += usize::from(!guard.allows(&light, ms(step * 50)));
        }
        assert!(held > 30, "{held}");
    }
}
