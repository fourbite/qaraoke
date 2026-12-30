//! The picture that moves with the instruments: a shape for each group of them, which grows with what they play.

use std::time::{Duration, Instant};

use gpui::{
    Bounds, Corners, IntoElement, Pixels, Rgba, Size, Styled, canvas, fill, point, px, size,
};
use qaraoke_engine::{Instruments, Strengths};

use crate::theme::Colors;

/// The least time between two moments at which the picture begins to get brighter. More than three flashes in a
/// second are dangerous to some people, and drums can play many more notes than that.
const PAUSE: Duration = Duration::from_millis(500);

/// How long it gets brighter then.
const RISE: Duration = Duration::from_millis(120);

/// How long it takes to lose about two thirds of what is too much, in seconds.
const FADE: f32 = 0.25;

/// A smaller difference is not worth waiting for the next one.
const NOTICED: f32 = 0.05;

/// How far each shape is up, from 0 to 1, in the order of [`Instruments::ALL`].
pub type Levels = [f32; Instruments::COUNT];

/// Nothing plays.
pub const REST: Levels = [0.; Instruments::COUNT];

/// Follows the instruments as closely as nobody gets hurt.
#[derive(Default)]
pub struct Motion {
    levels: Levels,
    rise: Option<Rise>,
    last: Option<Instant>,
}

#[derive(Clone, Copy)]
struct Rise {
    start: Instant,
    from: Levels,
    to: Levels,
}

impl Motion {
    /// `now` is real time and not a place in the song, because a flash is as quick as people see it: at another
    /// speed, or while somebody jumps through the song.
    pub fn follow(&mut self, strengths: Strengths, now: Instant) -> Levels {
        let wanted = Instruments::ALL.map(|instruments| strengths.of(instruments));
        let last = self.last.replace(now).unwrap_or(now);
        // untested: nobody can see whether a difference of just this much counts
        let is_stronger = (0..wanted.len()).any(|at| wanted[at] > self.levels[at] + NOTICED);
        let may_rise = self.rise.is_none_or(|rise| now >= rise.start + PAUSE);
        if is_stronger && may_rise {
            let level = self.levels;
            self.rise = Some(Rise {
                start: now,
                from: level,
                to: std::array::from_fn(|at| wanted[at].max(level[at])),
            });
        }
        // Also with a frame that comes late, the end of the rise is seen. What is not stronger waits for it, so that
        // the light of all shapes together goes up once and not down in between.
        let rise = self.rise.filter(|rise| last < rise.start + RISE);
        self.levels = if let Some(Rise { start, from, to }) = rise {
            let part = (now - start).as_secs_f32() / RISE.as_secs_f32();
            std::array::from_fn(|at| from[at] + (to[at] - from[at]) * part.min(1.))
        } else {
            let kept = (-(now - last).as_secs_f32() / FADE).exp();
            std::array::from_fn(|at| {
                let end = wanted[at].min(self.levels[at]);
                end + (self.levels[at] - end) * kept
            })
        };
        self.levels
    }
}

/// From left to right: whose shape it is, and its height at rest and at its highest, as a part of the window.
const SHAPES: [(Instruments, f32, f32); Instruments::COUNT] = [
    (Instruments::Strings, 0.22, 0.80),
    (Instruments::Bass, 0.14, 0.66),
    (Instruments::Drums, 0.28, 0.92),
    (Instruments::Keys, 0.16, 0.70),
    (Instruments::Melody, 0.24, 0.84),
];

/// The part of its place that a shape fills. No two are ever in the same place, so none can flash with another.
const WIDTH: f32 = 0.88;

/// The colour of a shape at rest, on the way from `background` to `surface`.
const DIM: f32 = 0.4;

pub fn picture(levels: Levels, colors: Colors) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |area, _, window, _| {
            for (place, shape) in SHAPES.into_iter().enumerate() {
                let (mut bounds, color) = shape_at(place, shape, levels, area.size, colors);
                bounds.origin += area.origin;
                let round = bounds.size.width * 0.12;
                window.paint_quad(fill(bounds, color).corner_radii(Corners {
                    top_left: round,
                    top_right: round,
                    bottom_left: px(0.),
                    bottom_right: px(0.),
                }));
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

/// Where a shape is in a window, and in which colour. That is never brighter than `surface`, so that every text can
/// be read on it.
fn shape_at(
    place: usize,
    (instruments, low, high): (Instruments, f32, f32),
    levels: Levels,
    window: Size<Pixels>,
    colors: Colors,
) -> (Bounds<Pixels>, Rgba) {
    let level = levels[instruments as usize];
    let room = window.width / SHAPES.len() as f32;
    let left = room * (place as f32 + (1. - WIDTH) / 2.);
    let height = window.height * (low + (high - low) * level);
    let bounds = Bounds::new(
        point(left, window.height - height),
        size(room * WIDTH, height),
    );
    let part = DIM + (1. - DIM) * level;
    let mix = |from: f32, to: f32| from + (to - from) * part;
    let color = Rgba {
        r: mix(colors.background.r, colors.surface.r),
        g: mix(colors.background.g, colors.surface.g),
        b: mix(colors.background.b, colors.surface.b),
        a: 1.,
    };
    (bounds, color)
}

#[cfg(test)]
mod tests;
