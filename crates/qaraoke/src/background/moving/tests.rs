use super::*;
use crate::theme::{self, Theme};

const FRAME: Duration = Duration::from_millis(10);

const WINDOW: Size<Pixels> = Size {
    width: px(1000.),
    height: px(600.),
};

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// All five as strong as this.
fn all(strength: f32) -> Strengths {
    Strengths::new([strength; Instruments::COUNT])
}

/// The levels of each frame, for strengths that depend on the milliseconds since the start.
fn frames(length: u64, strengths: impl Fn(u64) -> Strengths) -> Vec<Levels> {
    let (mut motion, start) = (Motion::default(), Instant::now());
    let frame = |at: u64| motion.follow(strengths(at), start + ms(at));
    (0..length)
        .step_by(FRAME.as_millis() as usize)
        .map(frame)
        .collect()
}

/// The frames at which something begins to get brighter.
fn rises(light: &[f32]) -> Vec<usize> {
    let is_up = |at: usize| light[at + 1] > light[at] + 1e-6;
    let starts = (0..light.len() - 1).filter(|at| is_up(*at) && (*at == 0 || !is_up(at - 1)));
    starts.collect()
}

fn shapes(levels: Levels, theme: Theme) -> Vec<(Bounds<Pixels>, Rgba)> {
    let shape = |(place, shape)| shape_at(place, shape, levels, WINDOW, theme.colors());
    SHAPES.into_iter().enumerate().map(shape).collect()
}

fn light(color: Rgba) -> f32 {
    theme::luminance([color.r, color.g, color.b].map(theme::linear))
}

/// The light of the whole window. The shapes are never on top of each other.
fn whole_light(levels: Levels) -> f32 {
    let background = light(Theme::Night.colors().background);
    let more = |(bounds, color): (Bounds<Pixels>, Rgba)| {
        let part = (bounds.size.width * f32::from(bounds.size.height)) / px(600_000.);
        (light(color) - background) * part
    };
    shapes(levels, Theme::Night).into_iter().map(more).sum()
}

#[test]
fn a_hit_goes_up_at_once_and_fades() {
    let hit = |at| {
        all(if at < 50 {
            0.
        } else {
            0.8 * (-(at as f32 - 50.) / 300.).exp()
        })
    };
    let levels: Vec<_> = frames(1000, hit).iter().map(|levels| levels[0]).collect();
    assert_eq!(levels[..=5], [0.; 6]);
    assert!((0.3..0.5).contains(&levels[11]), "{}", levels[11]);
    assert!((levels[17] - 0.8).abs() < 0.01, "{}", levels[17]);
    assert!((0.3..0.6).contains(&levels[50]), "{}", levels[50]);
    assert!(levels[99] < 0.15, "{}", levels[99]);
}

#[test]
fn a_note_that_is_held_stays_up_and_a_weaker_one_goes_down_to_it() {
    let levels = frames(4000, |at| all(if at < 1000 { 0.9 } else { 0.4 }));
    assert!((levels[99][3] - 0.9).abs() < 0.01);
    assert!((0.5..0.8).contains(&levels[120][3]));
    assert!((levels[399][3] - 0.4).abs() < 0.01);
}

#[test]
fn a_stronger_note_goes_up_from_where_the_shape_is() {
    let levels = frames(2000, |at| all(if at < 1000 { 0.4 } else { 0.8 }));
    assert!((levels[99][3] - 0.4).abs() < 0.01);
    assert!((0.5..0.7).contains(&levels[106][3]), "{}", levels[106][3]);
    assert!((levels[112][3] - 0.8).abs() < 0.01);
}

/// Drums, bass and the others start again and again, each at another moment.
fn fast_music(at: u64) -> Strengths {
    let part = |every: u64, after: u64| 1. - ((at + after) % every) as f32 / every as f32;
    Strengths::new([
        part(60, 0),
        part(125, 30),
        part(170, 90),
        part(230, 10),
        part(310, 200),
    ])
}

#[test]
fn nothing_gets_brighter_more_than_twice_in_a_second() {
    let levels = frames(20_000, fast_music);
    let mut lights: Vec<Vec<f32>> = (0..Instruments::COUNT)
        .map(|shape| levels.iter().map(|levels| levels[shape]).collect())
        .collect();
    lights.push(levels.iter().map(|levels| whole_light(*levels)).collect());
    for light in lights {
        let rises = rises(&light);
        assert!(rises.len() > 20, "{} rises", rises.len());
        for pair in rises.windows(2) {
            assert!(pair[1] - pair[0] >= 50, "{pair:?}");
        }
    }
}

#[test]
fn what_is_hardly_stronger_does_not_move_it() {
    let levels = frames(3000, |at| all(if at < 1000 { 0.5 } else { 0.54 }));
    assert_eq!(
        rises(&levels.iter().map(|it| it[0]).collect::<Vec<_>>()),
        [0]
    );
    let levels = frames(3000, |at| all(if at < 1000 { 0.5 } else { 0.56 }));
    assert_eq!(
        rises(&levels.iter().map(|it| it[0]).collect::<Vec<_>>()).len(),
        2
    );
}

#[test]
fn a_late_frame_still_gets_to_the_top() {
    let (mut motion, start) = (Motion::default(), Instant::now());
    assert_eq!(motion.follow(all(1.), start), REST);
    assert_eq!(motion.follow(all(0.), start + ms(400)), [1.; 5]);
    // A pause of a minute leaves nothing.
    assert!(motion.follow(all(0.), start + ms(60_000))[0] < 0.001);
}

#[test]
fn it_fades_from_the_moment_it_is_up() {
    let (mut motion, start) = (Motion::default(), Instant::now());
    motion.follow(all(1.), start);
    assert_eq!(motion.follow(all(0.), start + RISE), [1.; 5]);
    let level = motion.follow(all(0.), start + RISE + ms(100))[0];
    assert!((level - 0.67).abs() < 0.01, "{level}");
}

#[test]
fn each_shape_grows_with_its_own_instruments() {
    for instruments in Instruments::ALL {
        let mut levels = REST;
        levels[instruments as usize] = 1.;
        let (rest, high) = (shapes(REST, Theme::Night), shapes(levels, Theme::Night));
        for (place, (whose, low, top)) in SHAPES.into_iter().enumerate() {
            assert_eq!(high[place] != rest[place], whose == instruments);
            let height = |shapes: &[(Bounds<Pixels>, Rgba)]| shapes[place].0.size.height / px(600.);
            assert!((height(&rest) - low).abs() < 0.001);
            let expected = if whose == instruments { top } else { low };
            assert!((height(&high) - expected).abs() < 0.001);
        }
    }
}

#[test]
fn the_shapes_stand_next_to_each_other_on_the_lower_edge() {
    let shapes = shapes([1.; 5], Theme::Night);
    for (bounds, _) in &shapes {
        assert!((bounds.bottom() - px(600.)).abs() < px(0.01));
        assert!((bounds.size.width - px(176.)).abs() < px(0.01));
    }
    assert!((shapes[0].0.left() - px(12.)).abs() < px(0.01));
    assert!((shapes[4].0.right() - px(988.)).abs() < px(0.01));
    for pair in shapes.windows(2) {
        assert!(pair[0].0.right() < pair[1].0.left());
    }
}

/// `theme.rs` tests that every text can be read on `surface` and on `background`.
#[test]
fn a_shape_is_never_brighter_than_the_surface() {
    for theme in Theme::ALL {
        let colors = theme.colors();
        let mut before = light(colors.background);
        for step in 0..=20 {
            let (_, color) = shapes([step as f32 / 20.; 5], theme)[0];
            let now = light(color);
            assert!(now > before, "{theme:?} at {step}");
            before = now;
        }
        assert!((before - light(colors.surface)).abs() < 1e-6);
    }
}
