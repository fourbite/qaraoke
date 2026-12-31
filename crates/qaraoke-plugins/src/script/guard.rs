//! Keeps pictures from flashing, whatever the scripts want.

use std::time::Duration;

use super::small::{COLUMNS, POINTS, ROWS, Signals, WAYS};

/// In no block that is this wide and high may more than a quarter flash: a third of the width and half of the height. The rules for
/// the web mean a quarter of what one sees at once, and from the sofa a television is little more than that.
const BLOCK: [usize; 2] = [COLUMNS.div_ceil(3), ROWS / 2];
const MOST: usize = BLOCK[0] * BLOCK[1] / 4;
/// The least time between two moments at which a point gets brighter, in milliseconds: twice in a second.
const PAUSE: u32 = 500;
/// A smaller difference is no flash. The rules for the web count from a tenth of the light of white on, and from a sixteenth of
/// the strongest red.
const NOTICED: Signals = [0.05, 0.0625];

/// Times are in milliseconds, and the first moment is [`PAUSE`]. So a 0 is long ago.
#[derive(Clone, Copy)]
struct Cell {
    /// The darkest since it last got brighter, or the brightest since it last got darker.
    turn: f32,
    rises: bool,
    rose: u32,
    /// When it last got brighter too soon after the time before.
    too_soon: u32,
}

/// What is followed at one point: the light and the red, for each choice of the texts.
type Point = [[Cell; 2]; WAYS];

/// Follows what was shown. Time is real time and not a place in the song, because a flash is as quick as people see it.
#[derive(Default)]
pub struct Guard {
    points: Vec<Point>,
    /// Only kept for its memory.
    next: Vec<Point>,
}

impl Guard {
    /// Whether this may be shown now. If not, what was shown before has to stay, and that is always allowed.
    pub fn allows(&mut self, seen: &[[Signals; WAYS]], now: Duration) -> bool {
        // After seven weeks it begins again at 0, and only what is between two times matters.
        let now = (now.as_millis() as u32).wrapping_add(PAUSE);
        if self.points.is_empty() {
            let begin = |light| Cell {
                turn: light,
                rises: false,
                rose: 0,
                too_soon: 0,
            };
            let points = seen.iter().map(|ways| ways.map(|way| way.map(begin)));
            self.points = points.collect();
            return true;
        }
        self.next.clone_from(&self.points);
        let mut flashes = Vec::with_capacity(POINTS);
        for (point, ways) in self.next.iter_mut().zip(seen) {
            let mut is_flash = false;
            for (cells, signals) in point.iter_mut().zip(ways) {
                for ((cell, value), noticed) in cells.iter_mut().zip(signals).zip(NOTICED) {
                    cell.follow(*value, noticed, now);
                    is_flash |= recently(cell.too_soon, now);
                }
            }
            flashes.push(is_flash);
        }
        let is_allowed = most_in_a_block(&flashes) <= MOST;
        if is_allowed {
            std::mem::swap(&mut self.points, &mut self.next);
        }
        is_allowed
    }
}

fn recently(time: u32, now: u32) -> bool {
    now.wrapping_sub(time) < PAUSE
}

/// How many of these are in the block with the most of them, wherever it is.
fn most_in_a_block(points: &[bool]) -> usize {
    const WIDE: usize = COLUMNS + 1;
    let [wide, high] = BLOCK;
    // For each corner between the points, how many are above and to the left of it.
    let mut sums = vec![0; WIDE * (ROWS + 1)];
    let mut most = 0;
    for (row, points) in points.chunks(COLUMNS).enumerate() {
        let mut count = 0;
        for (column, is_there) in points.iter().enumerate() {
            count += usize::from(*is_there);
            let corner = (row + 1) * WIDE + column + 1;
            sums[corner] = sums[corner - WIDE] + count;
            if row + 1 >= high && column + 1 >= wide {
                let above = corner - high * WIDE;
                most =
                    most.max(sums[corner] + sums[above - wide] - sums[above] - sums[corner - wide]);
            }
        }
    }
    most
}

impl Cell {
    fn follow(&mut self, value: f32, noticed: f32, now: u32) {
        // One that goes on in the same direction moves its turn along.
        self.turn = if self.rises {
            self.turn.max(value)
        } else {
            self.turn.min(value)
        };
        if (value - self.turn).abs() <= noticed {
            return;
        }
        self.rises = !self.rises;
        self.turn = value;
        if self.rises {
            if recently(self.rose, now) {
                self.too_soon = now;
            }
            self.rose = now;
        }
    }
}

#[cfg(test)]
mod tests;
