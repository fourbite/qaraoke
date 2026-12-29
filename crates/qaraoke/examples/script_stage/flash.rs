//! Keeps pictures from flashing, whatever the scripts want.
//!
//! It looks at the light of the whole screen in a grid, after all shapes of all scripts are on top of each other. One shape
//! alone says too little: a hundred small ones can flash together.

use std::time::Duration;

use gpui::Rgba;
use qaraoke::theme;

use super::picture::{Drawn, Form};

const COLUMNS: usize = 32;
const ROWS: usize = 18;
const CELLS: usize = COLUMNS * ROWS;
/// The part of the screen that may flash.
const MOST: usize = CELLS / 4;
/// Two in a second.
const PAUSE: Duration = Duration::from_millis(500);
/// A tenth of the light of white is what the rules for the web count.
const NOTICED: f32 = 0.1;

/// How bright each place is, from 0 to 1.
pub type Light = [f32; CELLS];

/// The shapes of one script, and the mean colours of its pictures.
pub struct Layer<'a> {
    pub shapes: Vec<Drawn<'a>>,
    pub images: &'a [[f32; 4]],
}

/// What the screen shows, as roughly as it is needed here.
pub fn light(background: Rgba, layers: &[Layer], width: f32) -> Light {
    let mut cells = [[background.r, background.g, background.b]; CELLS];
    let shapes = layers.iter().flat_map(|layer| {
        let images = layer.images;
        layer.shapes.iter().map(move |shape| (shape, images))
    });
    for (shape, images) in shapes {
        let mut color = shape.color;
        let [left, top, right, bottom] = bounds(shape.form);
        match shape.form {
            // Letters leave most of their place free.
            Form::Text { .. } => color.alpha *= 0.3,
            Form::Image { number, .. } => {
                let [red, green, blue, alpha] = images[*number];
                color.rgb = [red, green, blue];
                color.alpha = alpha;
            }
            _ => {}
        }
        let (across, down) = (width / COLUMNS as f32, 100. / ROWS as f32);
        // The cells whose middle is inside.
        let cells_of = |from: f32, to: f32, size: f32, most: usize| {
            let first = (from / size - 0.5).ceil().clamp(0., most as f32) as usize;
            let end = (to / size - 0.5).ceil().clamp(first as f32, most as f32) as usize;
            first..end
        };
        let [x, y] = shape.by;
        for row in cells_of(top + y, bottom + y, down, ROWS) {
            for column in cells_of(left + x, right + x, across, COLUMNS) {
                let at = [
                    (column as f32 + 0.5) * across - x,
                    (row as f32 + 0.5) * down - y,
                ];
                if covers(shape.form, at) {
                    for (under, over) in cells[row * COLUMNS + column].iter_mut().zip(color.rgb) {
                        *under += (over - *under) * color.alpha;
                    }
                }
            }
        }
    }
    cells.map(|cell| theme::luminance(cell.map(theme::linear)))
}

/// The part of the width that words can be on, and where it is dark behind them.
pub const WORDS: f32 = 0.6;

/// The brightest place for words between these two heights.
pub fn brightest(light: &Light, from: f32, to: f32) -> f32 {
    let rows = light.chunks(COLUMNS).enumerate();
    let near = rows.filter(|(row, _)| {
        let top = *row as f32 * 100. / ROWS as f32;
        top < to && top + 100. / ROWS as f32 > from
    });
    let free = (COLUMNS as f32 * (1. - WORDS) / 2.) as usize;
    near.flat_map(|(_, row)| &row[free..COLUMNS - free])
        .copied()
        .fold(0., f32::max)
}

/// Left, top, right and bottom.
fn bounds(form: &Form) -> [f32; 4] {
    match form {
        Form::Rect { at, .. } | Form::Image { at, .. } => {
            [at[0], at[1], at[0] + at[2], at[1] + at[3]]
        }
        Form::Circle { at, radius } => [
            at[0] - radius,
            at[1] - radius,
            at[0] + radius,
            at[1] + radius,
        ],
        Form::Text { at, size, text } => {
            let half = text.chars().count() as f32 * size * 0.25;
            [
                at[0] - half,
                at[1] - size / 2.,
                at[0] + half,
                at[1] + size / 2.,
            ]
        }
        Form::Path(points) => points.iter().fold(
            [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
            |[left, top, right, bottom], [x, y]| {
                [left.min(*x), top.min(*y), right.max(*x), bottom.max(*y)]
            },
        ),
        Form::Group(_) => [0.; 4],
    }
}

/// Only for a place inside of the bounds.
fn covers(form: &Form, [x, y]: [f32; 2]) -> bool {
    match form {
        Form::Circle { at, radius } => (x - at[0]).hypot(y - at[1]) <= *radius,
        Form::Path(points) => {
            let ends = points.iter().cycle().skip(1);
            let crossed = points.iter().zip(ends).filter(|(one, other)| {
                (one[1] > y) != (other[1] > y)
                    && x < (other[0] - one[0]) * (y - one[1]) / (other[1] - one[1]) + one[0]
            });
            crossed.count() % 2 == 1
        }
        _ => true,
    }
}

#[derive(Clone, Copy)]
struct Cell {
    /// The darkest since it last got brighter, or the brightest since it last got darker.
    turn: f32,
    rises: bool,
    rose: Option<Duration>,
    /// When it last got brighter too soon after the time before.
    too_soon: Option<Duration>,
}

/// Follows what was shown. Time is real time, as for the picture that moves with the instruments.
pub struct Guard {
    cells: Option<[Cell; CELLS]>,
}

impl Guard {
    pub fn new() -> Self {
        Self { cells: None }
    }

    /// Whether this may be shown now. If not, what was shown before has to stay, and that is always allowed.
    pub fn allows(&mut self, light: &Light, now: Duration) -> bool {
        let Some(shown) = &self.cells else {
            self.cells = Some(light.map(|light| Cell {
                turn: light,
                rises: false,
                rose: None,
                too_soon: None,
            }));
            return true;
        };
        let mut next = *shown;
        for (cell, light) in next.iter_mut().zip(light) {
            cell.follow(*light, now);
        }
        let flashes = next.iter().filter(|cell| recently(cell.too_soon, now));
        let is_allowed = flashes.count() <= MOST;
        if is_allowed {
            self.cells = Some(next);
        }
        is_allowed
    }
}

fn recently(time: Option<Duration>, now: Duration) -> bool {
    time.is_some_and(|time| now < time + PAUSE)
}

impl Cell {
    fn follow(&mut self, light: f32, now: Duration) {
        if self.rises {
            self.turn = self.turn.max(light);
            if light < self.turn - NOTICED {
                self.rises = false;
                self.turn = light;
            }
            return;
        }
        self.turn = self.turn.min(light);
        if light > self.turn + NOTICED {
            if recently(self.rose, now) {
                self.too_soon = Some(now);
            }
            self.rose = Some(now);
            self.rises = true;
            self.turn = light;
        }
    }
}
