//! The fireworks behind the greeting.

use std::{f32::consts::TAU, rc::Rc, time::Duration};

use gpui::{
    Bounds, Context, Pixels, Point, Render, Rgba, Size, Window, canvas, fill, point, prelude::*,
    size,
};

use super::{Clock, moment::since_new_year};
use crate::{theme, title_bar};

/// How long the sparks of a burst are seen, in seconds.
const LIFE: f32 = 2.;

const SPARKS: usize = 48;

/// Each spark is drawn again where it was a moment ago, this many times.
const TRAIL: usize = 4;
const TRAIL_STEP: f32 = 0.04;

/// The bursts that the still picture shows, and how old they are in it.
const STILL: usize = 5;
const STILL_AGE: f32 = 0.7;

/// When each burst starts, in seconds after midnight, and where, as a part of the window.
///
/// The last one is over before the greeting is. There are never more than two in one second, because
/// quick flashes are dangerous to some people.
const BURSTS: [(f32, f32, f32); 14] = [
    (0.0, 0.50, 0.22),
    (0.8, 0.18, 0.30),
    (1.5, 0.82, 0.28),
    (2.4, 0.12, 0.72),
    (3.2, 0.88, 0.70),
    (4.3, 0.34, 0.18),
    (5.1, 0.68, 0.20),
    (6.1, 0.15, 0.45),
    (7.0, 0.85, 0.42),
    (8.0, 0.50, 0.15),
    (9.2, 0.25, 0.25),
    (10.0, 0.75, 0.25),
    (11.2, 0.12, 0.60),
    (12.4, 0.88, 0.55),
];

/// A view of its own, so that only this is told to draw again for each frame.
pub struct Fireworks {
    clock: Rc<Clock>,
}

type Colors = [Rgba; 4];

struct Spark {
    center: Point<Pixels>,
    size: Pixels,
    color: Rgba,
}

impl Fireworks {
    pub fn new(clock: Rc<Clock>) -> Self {
        Self { clock }
    }

    fn sparks(&self, stands_still: bool, window: Size<Pixels>, colors: Colors) -> Vec<Spark> {
        if stands_still {
            return still(window, colors);
        }
        let since = (self.clock)().as_ref().and_then(since_new_year);
        since.map_or_else(Vec::new, |since| moving(since, window, colors))
    }
}

impl Render for Fireworks {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let stands_still = cx.reduce_motion();
        if !stands_still {
            window.request_animation_frame();
        }
        let sparks = self.sparks(stands_still, title_bar::room(window), theme::fireworks(cx));
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                for Spark {
                    center,
                    size: wide,
                    color,
                } in sparks
                {
                    let spark = Bounds::centered_at(bounds.origin + center, size(wide, wide));
                    window.paint_quad(fill(spark, color).corner_radii(wide / 2.));
                }
            },
        )
        .absolute()
        .inset_0()
    }
}

fn moving(since: Duration, window: Size<Pixels>, colors: Colors) -> Vec<Spark> {
    let since = since.as_secs_f32();
    let sparks = |index| burst(index, since - BURSTS[index].0, window, colors);
    (0..BURSTS.len()).flat_map(sparks).collect()
}

fn still(window: Size<Pixels>, colors: Colors) -> Vec<Spark> {
    let sparks = |index| burst(index, STILL_AGE, window, colors);
    (0..STILL).flat_map(sparks).collect()
}

/// The sparks of one burst when it is `age` seconds old.
fn burst(
    index: usize,
    age: f32,
    window: Size<Pixels>,
    colors: Colors,
) -> impl Iterator<Item = Spark> {
    let (_, x, y) = BURSTS[index];
    let start = point(window.width * x, window.height * y);
    let color = colors[index % colors.len()];
    let ages = (0..=TRAIL).map(move |step| age - step as f32 * TRAIL_STEP);
    ages.filter(|age| (0. ..LIFE).contains(age))
        .flat_map(move |age| {
            let left = 1. - age / LIFE;
            (0..SPARKS).map(move |spark| Spark {
                center: start + flight(spark, age) * f32::from(window.height),
                size: window.height * 0.008 * left,
                color: Rgba { a: left, ..color },
            })
        })
}

/// How far a spark is from the start of its burst, for a window one pixel high.
fn flight(spark: usize, age: f32) -> Point<Pixels> {
    let angle = TAU * spark as f32 / SPARKS as f32;
    // Three rings, one inside the other. The air slows them down, and then they fall.
    let reach = 0.08 * (1 + spark % 3) as f32 * (1. - (-3. * age).exp());
    let fall = 0.03 * age * age;
    point(
        Pixels::from(angle.cos() * reach),
        Pixels::from(angle.sin() * reach + fall),
    )
}

#[cfg(test)]
mod tests {
    use gpui::px;

    use super::super::moment::GREETING;
    use super::*;
    use crate::theme::Theme;

    fn colors() -> Colors {
        Theme::Night.colors().fireworks
    }

    const WINDOW: Size<Pixels> = Size {
        width: px(960.),
        height: px(600.),
    };

    fn at(millis: u64) -> Vec<Spark> {
        moving(Duration::from_millis(millis), WINDOW, colors())
    }

    /// The left, right, top and bottom end of the sparks.
    fn ends(sparks: &[Spark]) -> [f32; 4] {
        let ends = |along: fn(&Spark) -> Pixels| {
            let all = || sparks.iter().map(|spark| f32::from(along(spark)));
            [
                all().fold(f32::MAX, f32::min),
                all().fold(f32::MIN, f32::max),
            ]
        };
        let ([left, right], [top, bottom]) = (ends(|s| s.center.x), ends(|s| s.center.y));
        [left, right, top, bottom]
    }

    #[test]
    fn the_first_burst_opens_at_midnight_and_grows_around_its_start() {
        let [left, right, top, bottom] = ends(&at(0));
        assert_eq!([left, right, top, bottom], [480., 480., 132., 132.]);

        let [left, right, top, bottom] = ends(&at(500));
        assert!((left + right - 960.).abs() < 1., "{left} {right}");
        assert!((200. ..260.).contains(&(right - left)), "{left} {right}");
        assert!((200. ..260.).contains(&(bottom - top)), "{top} {bottom}");
    }

    #[test]
    fn sparks_fall_get_smaller_and_fade() {
        let burst = |age| burst(0, age, WINDOW, colors()).collect::<Vec<_>>();
        let (young, old) = (burst(0.5), burst(1.9));
        let middle = |sparks| {
            let [_, _, top, bottom] = ends(sparks);
            (top + bottom) / 2.
        };
        assert!(middle(&old) > middle(&young) + 30.);
        assert_eq!(young[0].size, px(600. * 0.008 * 0.75));
        assert_eq!(young[0].color.a, 0.75);
        assert!(old[0].size < px(0.5) && old[0].color.a < 0.1);
    }

    #[test]
    fn a_burst_is_over_after_its_life() {
        assert_eq!(burst(0, -0.1, WINDOW, colors()).count(), 0);
        assert_eq!(burst(0, 0., WINDOW, colors()).count(), SPARKS);
        assert_eq!(burst(0, 1., WINDOW, colors()).count(), SPARKS * (TRAIL + 1));
        assert_eq!(burst(0, LIFE + 1., WINDOW, colors()).count(), 0);
    }

    #[test]
    fn there_are_fireworks_until_just_before_the_end_of_the_greeting() {
        for second in 0..14 {
            assert!(!at(second * 1000).is_empty(), "{second}");
        }
        assert!(at(GREETING.as_millis() as u64 - 100).is_empty());
    }

    #[test]
    fn no_second_has_more_than_two_bursts() {
        for bursts in BURSTS.windows(3) {
            assert!(bursts[2].0 - bursts[0].0 > 1.);
        }
    }

    #[test]
    fn bursts_that_follow_each_other_have_their_own_colors() {
        for pair in [0, 1, 2, 3, 4].windows(2) {
            let color = |index| burst(index, 0., WINDOW, colors()).next().unwrap().color;
            assert_ne!(color(pair[0]), color(pair[1]));
        }
    }

    #[test]
    fn the_still_picture_shows_every_burst_in_the_window() {
        let sparks = still(WINDOW, colors());
        assert_eq!(sparks.len(), STILL * SPARKS * (TRAIL + 1));
        let [left, right, top, bottom] = ends(&sparks);
        assert!(left < 100. && right > 860. && top < 100. && bottom > 450.);
    }
}
