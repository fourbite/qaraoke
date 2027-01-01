//! Keeps pictures from flashing, whatever the scripts want.

use std::time::Duration;

use super::small::{COLUMNS, Ink, MOST_TEXTS, POINTS, ROWS, Seen, Signals, WAYS};

/// In no block that is this wide and high may more than a quarter flash: a third of the width and half of the height. The rules for
/// the web mean a quarter of what one sees at once, and from the sofa a television is little more than that.
const BLOCK: [usize; 2] = [COLUMNS.div_ceil(3), ROWS / 2];
const MOST: usize = BLOCK[0] * BLOCK[1] / 4;
/// The least time between two moments at which a point gets brighter, in milliseconds: twice in a second.
const PAUSE: u32 = 500;
/// A smaller difference is no flash. The rules for the web count from a tenth of the light of white on, and from a sixteenth of
/// the strongest red.
const NOTICED: Signals = [0.05, 0.0625];

/// The points of a tile, in both directions. Each point of a floor of lamps can be quiet while its lamps take turns, and only the
/// light of all of them together flashes.
const TILE: usize = 8;
const TILE_COLUMNS: usize = COLUMNS / TILE;
const TILE_ROWS: usize = ROWS / TILE;
/// About a block, in tiles.
const TILES: [usize; 2] = [5, 4];
/// The same as `NOTICED` for the light of many points together. That is a little rough, because the points lie anywhere.
const NOTICED_TOGETHER: f32 = 0.1;

/// What gets brighter within this time does so at the same moment for the eye, in milliseconds.
const MOMENT: u32 = 100;
/// The points of a piece, in both directions. Points that get brighter together are counted in pieces, because a block of them is
/// as large as [`BLOCK`], and one of tiles is not.
const PIECE: usize = 4;
const PIECE_COLUMNS: usize = COLUMNS / PIECE;
/// A block, in pieces.
const PIECES: [usize; 2] = [BLOCK[0].div_ceil(PIECE), BLOCK[1] / PIECE];
/// The places that a block of pieces can have.
const PLACES: [usize; 2] = [PIECE_COLUMNS - PIECES[0] + 1, ROWS / PIECE - PIECES[1] + 1];
/// When more points of a block than this quarter get brighter at the same moment, the block flashes, also when each time it is
/// other points. The mean of a block hardly tells that for lamps in dark colours.
const MOST_TOGETHER: usize = PIECES[0] * PIECES[1] * PIECE * PIECE / 4;

/// Times are in milliseconds, and the first moment is [`PAUSE`]. So a 0 is long ago.
#[derive(Clone, Copy)]
struct Cell {
    /// The darkest since it last got brighter, or the brightest since it last got darker.
    turn: f32,
    rises: bool,
    rose: u32,
    /// When it last got darker.
    fell: u32,
    /// When it last got brighter too soon after the time before.
    too_soon: u32,
    /// By how much it got brighter the last time.
    swing: f32,
}

/// What is followed at one place: the light and the red, for each choice of the texts.
type Cells = [[Cell; 2]; WAYS];
type Ways = [Signals; WAYS];
/// How many there are of them for a point.
const SIGNALS: usize = WAYS * 2;
type Counts = [usize; SIGNALS];

#[derive(Clone)]
struct Point {
    cells: Cells,
    /// The same for what it does together with others. A text that only moves takes its light along, so that is left out here.
    together: Cells,
    texts: Texts,
}

/// The texts on a point, each as it was when it last counted as another one there. A point that a text has only just come to does
/// not count it again before it has gone on from there.
type Texts = [Option<Ink>; MOST_TEXTS];

/// What a place went through since the frame before: its darkest, its brightest and what is there now. It is all the same where no
/// text changed. Where one did, there can have been ink and none.
type Way = [Ways; 3];

#[derive(Clone, Default)]
struct Followed {
    points: Vec<Point>,
    tiles: Vec<Cells>,
    blocks: Vec<Cells>,
    /// When the last flash of each block began that many of its points made together.
    lit: Vec<[u32; SIGNALS]>,
}

/// Follows what was shown. Time is real time and not a place in the song, because a flash is as quick as people see it.
#[derive(Default)]
pub struct Guard {
    followed: Followed,
    /// Only kept for its memory.
    next: Followed,
}

impl Guard {
    /// Whether this may be shown now. If not, what was shown before has to stay, and that is always allowed.
    pub fn allows(&mut self, seen: &[Seen], inks: &[Ink], now: Duration) -> bool {
        // After seven weeks it begins again at 0, and only what is between two times matters.
        let now = (now.as_millis() as u32).wrapping_add(PAUSE);
        if self.followed.points.is_empty() {
            self.followed = Followed::new(seen, inks);
            return true;
        }
        let Followed {
            points,
            tiles,
            blocks,
            lit,
        } = &self.followed;
        self.next.points.clone_from(points);
        self.next.tiles.clone_from(tiles);
        self.next.blocks.clone_from(blocks);
        self.next.lit.clone_from(lit);
        let is_allowed = self.next.follow(seen, inks, now);
        if is_allowed {
            std::mem::swap(&mut self.followed, &mut self.next);
        }
        is_allowed
    }
}

impl Followed {
    fn new(seen: &[Seen], inks: &[Ink]) -> Self {
        let begin = |ways: Ways| ways.map(|way| way.map(Cell::new));
        let points = seen.iter().map(|seen| Point {
            cells: begin(seen.ways),
            together: begin(seen.ways),
            texts: texts_of(seen, inks),
        });
        let mut means = Means::default();
        for (spot, seen) in seen.iter().enumerate() {
            means.add(spot, &[seen.ways; 3]);
        }
        let begin = |ways: &Way| begin(ways[2]);
        Self {
            points: points.collect(),
            tiles: means.tiles().iter().map(begin).collect(),
            blocks: means.blocks().iter().map(begin).collect(),
            lit: vec![[0; SIGNALS]; PLACES[0] * PLACES[1]],
        }
    }

    /// Whether nothing large flashes with this.
    fn follow(&mut self, seen: &[Seen], inks: &[Ink], now: u32) -> bool {
        let mut means = Means::default();
        let mut flashes = Vec::with_capacity(POINTS);
        // The light of what flashes by itself, in each tile.
        let mut known = vec![Ways::default(); self.tiles.len()];
        for (spot, (point, seen)) in self.points.iter_mut().zip(seen).enumerate() {
            let (is_flash, way) = point.follow(seen, texts_of(seen, inks), now);
            means.add(spot, &way);
            flashes.push(is_flash);
            if is_flash {
                add(&mut known[tile_of(spot)], &swings(&point.cells), 1.);
            }
        }
        let together = [NOTICED_TOGETHER; 2];
        let all = (TILE * TILE) as f32;
        for (tile, (cells, way)) in self.tiles.iter_mut().zip(means.tiles()).enumerate() {
            if !follow(cells, &way, together, &scaled(&known[tile], 1. / all), now) {
                continue;
            }
            known[tile] = scaled(&swings(cells), all);
            let rows = (0..TILE).map(|row| {
                let start =
                    (tile / TILE_COLUMNS * TILE + row) * COLUMNS + tile % TILE_COLUMNS * TILE;
                start..start + TILE
            });
            rows.for_each(|row| flashes[row].fill(true));
        }
        // Tiles can take turns too.
        let mut is_quiet = most_in_a_block(&flashes) <= MOST;
        for (block, (cells, way)) in self.blocks.iter_mut().zip(means.blocks()).enumerate() {
            let known = in_block(block, &known);
            is_quiet &= !follow(cells, &way, together, &known, now);
        }
        is_quiet && !self.lights_up_again(now)
    }

    /// Whether many points of a block get brighter together too soon after the time before, also when they are other ones.
    fn lights_up_again(&mut self, now: u32) -> bool {
        let mut pieces = vec![[0; SIGNALS]; PIECE_COLUMNS * ROWS / PIECE];
        for (spot, point) in self.points.iter().enumerate() {
            add_counts(&mut pieces[square_of(spot, PIECE)], &point.brighter(now));
        }
        let mut is_flash = false;
        for block in 0..self.lit.len() {
            let counts = count_in(block, &pieces).into_iter().enumerate();
            for (signal, _) in counts.filter(|(_, count)| *count > MOST_TOGETHER) {
                let lit = self.lit[block][signal];
                if recently(lit, now) {
                    is_flash |= self.was_dark(block, signal, now.wrapping_sub(lit), now);
                } else {
                    self.lit[block][signal] = now;
                }
            }
        }
        is_flash
    }

    /// Whether many points of a block got darker since its last flash, and many brighter only after that. Without it, this is still
    /// the same flash: a colour that wipes over the stage, or one that fades into another. `lit` is how long ago that began.
    fn was_dark(&self, block: usize, signal: usize, lit: u32, now: u32) -> bool {
        let [wide, high] = PIECES.map(|pieces| pieces * PIECE);
        let [left, top] = [block % PLACES[0], block / PLACES[0]].map(|pieces| pieces * PIECE);
        let rows = (top..top + high).map(|row| &self.points[row * COLUMNS + left..][..wide]);
        let cells = rows
            .flatten()
            .map(|point| point.together.as_flattened()[signal]);
        let mut fell: Vec<_> = cells
            .clone()
            .map(|cell| now.wrapping_sub(cell.fell))
            .filter(|fell| *fell <= lit)
            .collect();
        if fell.len() <= MOST_TOGETHER {
            return false;
        }
        // The moment at which it was enough of them.
        let (_, dark, _) = fell.select_nth_unstable_by(MOST_TOGETHER, |one, other| other.cmp(one));
        let since = MOMENT.min(*dark);
        let rose = cells.filter(|cell| now.wrapping_sub(cell.rose) < since);
        rose.count() > MOST_TOGETHER
    }
}

fn texts_of(seen: &Seen, inks: &[Ink]) -> Texts {
    seen.inks.map(|ink| ink.map(|ink| inks[ink]))
}

/// Whether one of them flashes. What gets brighter by no more than what is `known` to flash in it is counted already.
fn follow(cells: &mut Cells, steps: &[Ways], noticed: Signals, known: &Ways, now: u32) -> bool {
    let mut is_flash = false;
    for (way, cells) in cells.iter_mut().enumerate() {
        for (which, cell) in cells.iter_mut().enumerate() {
            for step in steps {
                cell.follow(step[way][which], noticed[which], known[way][which], now);
            }
            is_flash |= recently(cell.too_soon, now);
        }
    }
    is_flash
}

impl Point {
    /// A 1 for each choice of the texts and each signal that has just got brighter.
    fn brighter(&self, now: u32) -> Counts {
        let cells = self.together.as_flattened();
        std::array::from_fn(|signal| usize::from(now.wrapping_sub(cells[signal].rose) < MOMENT))
    }

    /// Whether the point flashes, and what it adds to the light of many.
    fn follow(&mut self, seen: &Seen, texts: Texts, now: u32) -> (bool, Way) {
        let still = [seen.ways; 3];
        let mut has_changed = false;
        let mut has_only_moved = true;
        for (before, text) in self.texts.iter_mut().zip(texts) {
            // Where one comes or goes, the choices of the texts know it.
            if let (Some(before), Some(text)) = (*before, text) {
                if !text.is_other(&before) {
                    continue;
                }
                has_changed = true;
                has_only_moved &= before.text == text.text;
            }
            *before = text;
        }
        if !has_changed {
            let [cells, together] = [&mut self.cells, &mut self.together];
            follow(together, &still[..1], NOTICED, &Ways::default(), now);
            let is_flash = follow(cells, &still[..1], NOTICED, &Ways::default(), now);
            return (is_flash, still);
        }
        let of_all = |most: fn(f32, f32) -> f32| {
            let both =
                |one: Signals, other: Signals| [most(one[0], other[0]), most(one[1], other[1])];
            [seen.ways.into_iter().reduce(both).unwrap_or_default(); WAYS]
        };
        let way = [of_all(f32::min), of_all(f32::max), seen.ways];
        let is_flash = follow(&mut self.cells, &way, NOTICED, &Ways::default(), now);
        // A text that only moves takes its light along, so the one of many points stays about the same.
        let way = if has_only_moved { still } else { way };
        follow(&mut self.together, &way, NOTICED, &Ways::default(), now);
        (is_flash, way)
    }
}

/// The light of many points together.
struct Means(Vec<Way>);

impl Default for Means {
    fn default() -> Self {
        Self(vec![Way::default(); TILE_COLUMNS * TILE_ROWS])
    }
}

impl Means {
    fn add(&mut self, spot: usize, way: &Way) {
        let sum = &mut self.0[tile_of(spot)];
        sum.iter_mut()
            .zip(way)
            .for_each(|(sum, ways)| add(sum, ways, 1.));
    }

    fn tiles(&self) -> Vec<Way> {
        let part = 1. / (TILE * TILE) as f32;
        self.0
            .iter()
            .map(|sum| sum.map(|ways| scaled(&ways, part)))
            .collect()
    }

    fn blocks(&self) -> Vec<Way> {
        let steps = |step: usize| self.0.iter().map(|way| way[step]).collect::<Vec<_>>();
        let steps: [_; 3] = std::array::from_fn(steps);
        let block = |block: usize| std::array::from_fn(|step| in_block(block, &steps[step]));
        let [wide, high] = TILES;
        (0..(TILE_COLUMNS - wide + 1) * (TILE_ROWS - high + 1))
            .map(block)
            .collect()
    }
}

fn tile_of(spot: usize) -> usize {
    square_of(spot, TILE)
}

/// The number of the square that a point is in, when each is so wide and high.
fn square_of(spot: usize, size: usize) -> usize {
    spot / COLUMNS / size * (COLUMNS / size) + spot % COLUMNS / size
}

fn add_counts(sum: &mut Counts, counts: &Counts) {
    let both = sum.iter_mut().zip(counts);
    both.for_each(|(sum, count)| *sum += count);
}

/// The sum of the pieces of a block.
fn count_in(block: usize, pieces: &[Counts]) -> Counts {
    let [left, top] = [block % PLACES[0], block / PLACES[0]];
    let mut sum = [0; SIGNALS];
    for row in top..top + PIECES[1] {
        let pieces = &pieces[row * PIECE_COLUMNS + left..][..PIECES[0]];
        pieces.iter().for_each(|piece| add_counts(&mut sum, piece));
    }
    sum
}

/// The mean of a point in a block, from the sums of all tiles.
fn in_block(block: usize, tiles: &[Ways]) -> Ways {
    let [wide, high] = TILES;
    let columns = TILE_COLUMNS - wide + 1;
    let [left, top] = [block % columns, block / columns];
    let part = 1. / (wide * high * TILE * TILE) as f32;
    let mut mean = Ways::default();
    for row in top..top + high {
        for tile in &tiles[row * TILE_COLUMNS + left..][..wide] {
            add(&mut mean, tile, part);
        }
    }
    mean
}

fn add(sum: &mut Ways, ways: &Ways, part: f32) {
    let sums = sum.as_flattened_mut().iter_mut();
    sums.zip(ways.as_flattened())
        .for_each(|(sum, value)| *sum += value * part);
}

fn scaled(ways: &Ways, part: f32) -> Ways {
    ways.map(|way| way.map(|value| value * part))
}

fn swings(cells: &Cells) -> Ways {
    cells.map(|way| way.map(|cell| cell.swing))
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
    fn new(light: f32) -> Self {
        Self {
            turn: light,
            rises: false,
            rose: 0,
            fell: 0,
            too_soon: 0,
            swing: 0.,
        }
    }

    fn follow(&mut self, value: f32, noticed: f32, known: f32, now: u32) {
        // One that goes on in the same direction moves its turn along.
        let before = self.turn;
        if self.rises {
            self.turn = before.max(value);
            self.swing += self.turn - before;
        } else {
            self.turn = before.min(value);
        }
        if (value - self.turn).abs() <= noticed {
            return;
        }
        // A mean is never exactly the part of what it is made of.
        let is_known = (value - self.turn).abs() <= known + 0.01;
        self.rises = !self.rises;
        if self.rises {
            self.swing = value - self.turn;
            if recently(self.rose, now) && !is_known {
                self.too_soon = now;
            }
            self.rose = now;
        } else {
            self.fell = now;
        }
        self.turn = value;
    }
}

#[cfg(test)]
mod tests;
