//! The light of a picture, what is held back, and the darkness behind the lyrics.

use serde_json::{Value, json};

use super::{
    light::{Budget, Light, brightest, put_on},
    pictures::shapes,
    *,
};
use crate::{linear, luminance};

const WIDTH: f32 = 160.;
const NIGHT: f32 = 0.004;
/// What the darkest text of our themes bears.
const BEARABLE: f32 = 0.035;
const NO_IMAGES: &[ImageLight] = &[];

fn light_of(picture: &Picture, images: &[ImageLight], below: f32) -> Light {
    let mut light = Light::even(below);
    let shapes = picture.at(Moment::default());
    put_on(
        &mut light,
        &shapes,
        images,
        WIDTH,
        &mut Budget::new(100.),
        1,
    );
    light
}

/// The part of the screen that gets as bright as white.
fn covered(all: Value) -> f32 {
    let light = light_of(&shapes(all), NO_IMAGES, 0.);
    light.mean.iter().sum::<f32>() / light.mean.len() as f32
}

#[track_caller]
fn assert_near(one: f32, other: f32) {
    assert!((one - other).abs() < 0.004, "{one} is not {other}");
}

#[test]
fn each_shape_counts_with_what_it_covers() {
    assert_near(covered(json!([{"rect": [0, 0, 160, 100]}])), 1.);
    assert_near(covered(json!([{"rect": [-50, -50, 300, 300]}])), 1.);
    assert_near(covered(json!([{"rect": [40, 25, 80, 50]}])), 0.25);
    assert_near(covered(json!([{"rect": [160, 0, 50, 100]}])), 0.);
    assert_near(covered(json!([{"rect": [-50, 0, 50, 100]}])), 0.);
    assert_near(covered(json!([{"rect": [0, 100, 160, 50]}])), 0.);
    let circle = std::f32::consts::PI * 30. * 30. / 16_000.;
    assert_near(covered(json!([{"circle": [80, 50, 30]}])), circle);
    assert_near(
        covered(json!([{"path": [[0, 0], [160, 0], [0, 100]]}])),
        0.5,
    );
    // Where two sides cross, it is empty again: a square inside of a square.
    let ring = json!([{"path": [
        [40, 20], [120, 20], [120, 80], [40, 80], [40, 20], [60, 35], [100, 35], [100, 65], [60, 65], [60, 35],
    ]}]);
    assert_near(covered(ring), (80. * 60. - 40. * 30.) / 16_000.);
}

#[test]
fn small_shapes_and_thin_ones_count_too() {
    // Each is between the middles of the places.
    let mut squares = Vec::new();
    for x in 0..20 {
        for y in 0..20 {
            squares.push(json!({"rect": [x as f32 * 8. + 0.3, y as f32 * 5. + 0.2, 4, 2]}));
        }
    }
    let small = covered(json!(squares));
    assert!((0.18..=0.2).contains(&small), "{small}");
    assert_near(covered(json!([{"rect": [0, 50.1, 160, 0.2]}])), 0.002);
    let stripes: Vec<_> = (0..160)
        .map(|x| json!({"rect": [x, 0, 0.5, 100]}))
        .collect();
    let half = covered(json!(stripes));
    assert!((0.4..=0.5).contains(&half), "{half}");
}

#[test]
fn what_can_be_seen_through_counts_with_that() {
    let gray = json!([{"rect": [0, 0, 160, 100], "alpha": 0.25}]);
    assert_near(covered(gray), 0.25);
    let black = json!([
        {"rect": [0, 0, 160, 100]}, {"rect": [0, 0, 160, 100], "color": "#000000", "alpha": 0.5},
    ]);
    assert_near(covered(black), 0.5);
}

#[test]
fn the_brightest_thing_in_a_place_is_known_apart_from_its_mean() {
    let dot = shapes(json!([{"circle": [80, 50, 0.5]}]));
    let light = light_of(&dot, NO_IMAGES, NIGHT);
    let near = [70., 40., 90., 60.];
    assert_eq!(brightest(&light, near, WIDTH), 1.);
    assert_eq!(brightest(&light, [0., 0., 60., 40.], WIDTH), NIGHT);
    assert!(light.mean.iter().all(|mean| *mean < 0.2));
    // Something that covers all of it takes it away, and something beside it does not.
    let below = |over: Value| {
        let both = shapes(json!([{"circle": [80, 50, 0.5]}, over]));
        brightest(&light_of(&both, NO_IMAGES, NIGHT), near, WIDTH)
    };
    assert!(below(json!({"rect": [60, 30, 40, 40], "color": "#000000"})) < 0.01);
    assert_eq!(
        below(json!({"rect": [82, 30, 1, 40], "color": "#000000"})),
        1.
    );
    // Nothing is outside of a round corner.
    assert_eq!(
        below(json!({"rect": [79, 49, 40, 40], "round": 20, "color": "#000000"})),
        1.
    );
    // The gaps between dark letters stay bright.
    let text = shapes(json!([
        {"rect": [0, 0, 160, 100]}, {"text": "กกกกกกกกกกกก", "at": [80, 50], "size": 20, "color": "#000000"},
    ]));
    assert_eq!(brightest(&light_of(&text, NO_IMAGES, 0.), near, WIDTH), 1.);
}

/// White on the left and black on the right, or the other way round.
fn halves(is_left_bright: bool) -> ImageLight {
    let light = |x: usize| if (x < 32) == is_left_bright { 255 } else { 0 };
    let pixels: Vec<_> = (0..64 * 36)
        .map(|at| {
            let light = light(at % 64);
            [light, light, light, 255]
        })
        .collect();
    ImageLight::new(64, &pixels)
}

#[test]
fn an_image_is_bright_where_it_is_bright() {
    let picture = shapes(json!([{"image": "cat.png", "at": [40, 0, 80, 100], "alpha": 0.5}]));
    let light = light_of(&picture, &[halves(true)], 0.);
    assert_near(brightest(&light, [45., 10., 75., 90.], WIDTH), 0.5);
    assert_eq!(brightest(&light, [85., 10., 115., 90.], WIDTH), 0.);
}

/// How many shapes of each script are drawn at a moment.
fn counts(room: f32, pictures: &[Picture]) -> Vec<usize> {
    let mut budget = Budget::new(room);
    let mut light = Light::even(0.);
    let moment = Moment {
        at: ms(50),
        is_still: false,
    };
    let count = |(number, picture): (usize, &Picture)| {
        let coming = pictures.len() - number;
        let shapes = picture.at(moment);
        put_on(&mut light, &shapes, NO_IMAGES, WIDTH, &mut budget, coming)
    };
    pictures.iter().enumerate().map(count).collect()
}

#[test]
fn all_scripts_share_what_can_be_covered() {
    let many = |shape: Value, count: usize| shapes(json!(vec![shape; count]));
    let whole = |count| many(json!({"rect": [-9, -9, 300, 300]}), count);
    assert_eq!(counts(1., &[whole(500)]), [10]);
    assert_eq!(counts(1., &[whole(500), whole(500)]), [5, 5]);
    // What one leaves is for the others.
    assert_eq!(counts(1., &[whole(2), whole(500)]), [2, 8]);
    assert_eq!(counts(0.5, &[whole(500)]), [5]);
    assert_eq!(counts(0.05, &[whole(500)]), [0]);
    let half = || many(json!({"rect": [-80, 0, 160, 100]}), 500);
    assert_eq!(counts(1., &[half()]), [20]);
    let small = || many(json!({"rect": [1, 1, 5, 5]}), 500);
    assert_eq!(counts(1., &[small(), small()]), [500, 500]);
    let circles = many(json!({"circle": [80, 50, 25]}), 500);
    assert_eq!(counts(1., &[circles]), [64]);
    // A path takes longer to draw, and more so with many corners.
    let square = json!({"path": [[-9, -9], [300, -9], [300, 300], [-9, 300]]});
    assert_eq!(counts(1., &[many(square, 500)]), [6]);
    let mut corners = vec![json!([-9, -9]), json!([300, -9]), json!([300, 300])];
    corners.extend((0..21).map(|corner| json!([-9, 300 - corner])));
    assert_eq!(counts(1., &[many(json!({"path": corners}), 100)]), [2]);
    // A rectangle that turns is drawn as one.
    let turned =
        json!({"rect": [-200, -200, 600, 600], "move": {"turn": 45, "over": 50, "again": "back"}});
    assert_eq!(counts(1., &[many(turned, 500)]), [6]);
    // What is outside of the screen costs nothing.
    let outside = many(json!({"rect": [200, 0, 300, 300]}), 500);
    assert_eq!(counts(1., &[outside]), [500]);
}

fn layer(picture: Picture, images: Vec<ImageLight>, has_lyrics: bool) -> Layer {
    Layer {
        owner: 0,
        picture: Arc::new(picture),
        images: images.into(),
        has_lyrics,
    }
}

fn wanted(layers: Vec<Layer>) -> Wanted {
    Wanted {
        layers,
        moment: Moment::default(),
        is_moving: false,
        width: WIDTH,
        below: NIGHT,
    }
}

fn lyrics_at(area: Area) -> Words {
    Words {
        lyrics: Some(area),
        top: None,
    }
}

fn in_the_middle(lyrics: &Lyrics) -> Words {
    lyrics_at([20., lyrics.y - 10., 140., lyrics.y + 20.])
}

/// When one of these comes after the other every so many ms, for ten seconds: the times at which one takes the place of the
/// other.
fn changes(every: u64, one: Layer, other: Layer) -> Vec<u64> {
    let mut look = Look::default();
    let mut changes = Vec::new();
    let mut last = None;
    for at in (0..10_000).step_by(10) {
        let is_other = at / every % 2 == 1;
        let now = if is_other { &other } else { &one };
        let words = |_: &Lyrics| Words::default();
        let shown = look.follow(wanted(vec![now.clone()]), words, BEARABLE, ms(at));
        let shows_other = Arc::ptr_eq(&shown.layers[0].picture, &other.picture);
        assert_eq!(shown.is_held, shows_other != is_other);
        if last
            .replace(shows_other)
            .is_some_and(|last| last != shows_other)
        {
            changes.push(at);
        }
    }
    changes
}

#[test]
fn nothing_large_flashes_whatever_it_is_made_of() {
    let mut tiles = Vec::new();
    for x in 0..20 {
        for y in 0..20 {
            tiles.push(json!({"rect": [x * 8, y * 5, 5.4, 4.8]}));
        }
    }
    let letters: Vec<_> = (0..10)
        .map(|row| json!({"text": "█".repeat(23), "at": [80, row * 10 + 5], "size": 10}))
        .collect();
    let dark = || layer(shapes(json!([])), Vec::new(), true);
    let image = |is_left_bright| {
        let whole = json!([{"image": "cat.png", "at": [0, 0, 160, 100]}]);
        layer(shapes(whole), vec![halves(is_left_bright)], true)
    };
    let bright = |all: Value| layer(shapes(all), Vec::new(), true);
    for (name, one, other) in [
        ("one", dark(), bright(json!([{"rect": [0, 0, 160, 100]}]))),
        ("small", dark(), bright(json!(tiles))),
        ("letters", dark(), bright(json!(letters))),
        ("image", image(true), image(false)),
    ] {
        assert_eq!(changes(500, one.clone(), other.clone()).len(), 19, "{name}");
        for every in [100, 50, 30, 10] {
            let changes = changes(every, one.clone(), other.clone());
            // Two in a second, and each is there and gone again.
            assert!(
                (10..=41).contains(&changes.len()),
                "{name} {every}: {changes:?}"
            );
        }
    }
    let small = bright(json!([{"rect": [0, 0, 40, 40]}]));
    assert_eq!(changes(50, dark(), small).len(), 199);
}

#[test]
fn it_is_dark_behind_the_words_where_a_script_is_bright() {
    let white = json!([{"rect": [0, 0, 160, 100]}]);
    let mut look = Look::default();
    let bright = |all: &Value| wanted(vec![layer(shapes(all.clone()), Vec::new(), true)]);
    let shown = look.follow(bright(&json!([])), in_the_middle, BEARABLE, ms(0));
    assert_eq!(shown.shaded[0].1, 0.);
    let shown = look.follow(bright(&white), in_the_middle, BEARABLE, ms(1000));
    // As the graphics card mixes it: white below a black layer.
    let left = luminance([linear(1. - shown.shaded[0].1); 3]);
    assert!(left <= BEARABLE, "{left}");
    assert!(left > BEARABLE / 4., "{left} is darker than it has to be");
    let shade = shown.shaded[0].1;
    // It stays for the rest of the song.
    let shown = look.follow(bright(&json!([])), in_the_middle, BEARABLE, ms(2000));
    assert_eq!(shown.shaded[0].1, shade);
    look.begin_song();
    let shown = look.follow(bright(&json!([])), in_the_middle, BEARABLE, ms(3000));
    assert_eq!(shown.shaded[0].1, 0.);
    // Beside the words, everything may be as bright as it likes.
    let beside = json!([{"rect": [0, 0, 160, 20]}, {"rect": [0, 80, 160, 20]}]);
    let shown = look.follow(bright(&beside), in_the_middle, BEARABLE, ms(4000));
    assert_eq!(shown.shaded[0].1, 0.);
}

#[test]
fn every_brightness_is_dark_enough_behind_the_words() {
    for value in 0..=50 {
        let value = value as f32 / 50.;
        let bright = luminance([linear(value); 3]);
        let shade = look::shade(bright, BEARABLE);
        let left = luminance([linear(value * (1. - shade)); 3]);
        assert!(left <= BEARABLE + 1e-4, "{value}: {left}");
    }
    assert_eq!(look::shade(1., 0.), 1.);
}

#[test]
fn a_longer_line_gets_darker_also_while_a_picture_is_held() {
    let bright_edges = json!([{"rect": [0, 0, 20, 100]}, {"rect": [140, 0, 20, 100]}]);
    let one = wanted(vec![layer(shapes(bright_edges), Vec::new(), true)]);
    let white = wanted(vec![layer(
        shapes(json!([{"rect": [0, 0, 160, 100]}])),
        Vec::new(),
        true,
    )]);
    let mut look = Look::default();
    look.follow(
        one.clone(),
        |_| lyrics_at([40., 40., 120., 60.]),
        BEARABLE,
        ms(0),
    );
    look.follow(white.clone(), |_| Words::default(), BEARABLE, ms(20));
    look.follow(one, |_| Words::default(), BEARABLE, ms(40));
    let shown = look.follow(
        white,
        |_| lyrics_at([10., 40., 150., 60.]),
        BEARABLE,
        ms(60),
    );
    assert!(shown.is_held);
    assert_eq!(shown.shaded[0].0, Some([10., 40., 150., 60.]));
    assert!(shown.shaded[0].1 > 0.5, "{}", shown.shaded[0].1);
}

#[test]
fn the_lyrics_are_where_the_one_with_the_stage_puts_them() {
    let at = |y: f32, has_lyrics| {
        let mut picture = shapes(json!([]));
        picture.lyrics.y = y;
        layer(picture, Vec::new(), has_lyrics)
    };
    let mut look = Look::default();
    let layers = vec![at(20., false), at(70., true), at(30., false)];
    let shown = look.follow(wanted(layers), in_the_middle, BEARABLE, ms(0));
    assert_eq!(shown.lyrics.y, 70.);
    let shown = look.follow(
        wanted(vec![at(20., false)]),
        in_the_middle,
        BEARABLE,
        ms(10),
    );
    assert_eq!(shown.lyrics, Lyrics::default());
}

#[test]
fn colors_that_cannot_be_read_or_told_apart_are_not_taken() {
    let usual = [[1., 0.7, 0.1], [0.96, 0.95, 1.]];
    let with = |sung, rest| {
        let lyrics = Lyrics {
            sung,
            rest,
            ..Lyrics::default()
        };
        look::colors(&lyrics, usual, BEARABLE)
    };
    assert_eq!(with(None, None), usual);
    let blue = [0.4, 0.7, 1.];
    assert_eq!(with(Some(blue), None), [blue, usual[1]]);
    let dark = [0.2, 0.2, 0.3];
    assert_eq!(with(Some(dark), Some(dark)), usual);
    // Each can be read, but nobody sees how far the line is sung.
    assert_eq!(with(Some([0.9; 3]), Some([0.92; 3])), usual);
    // The sung one may also be the brighter one.
    let (white, gray) = ([1.; 3], [0.65; 3]);
    assert_eq!(with(Some(white), Some(gray)), [white, gray]);
}

#[test]
fn what_is_fine_in_a_path_or_an_image_is_seen_too() {
    // A comb whose teeth are between the lines of four in each place.
    let mut points = vec![json!([0, 0])];
    let high = 100. / 18.;
    for tooth in 0..18 {
        let y = tooth as f32 * high;
        points.extend([
            json!([0.1, y + 0.05]),
            json!([160, y + 0.05]),
            json!([160, y + high * 0.12]),
            json!([0.1, y + high * 0.12]),
        ]);
    }
    points.push(json!([0, 100]));
    let comb = covered(json!([{"path": points}]));
    assert!(comb > 0.08, "{comb}");
    // A small image that is only bright away from the middle.
    let pixels: Vec<_> = (0..100)
        .map(|at| {
            if at % 10 == 0 {
                [255; 4]
            } else {
                [0, 0, 0, 255]
            }
        })
        .collect();
    let edge = ImageLight::new(10, &pixels);
    let picture = shapes(json!([{"image": "cat.png", "at": [70, 40, 5, 5]}]));
    let light = light_of(&picture, &[edge], 0.);
    assert_eq!(brightest(&light, [60., 30., 90., 60.], WIDTH), 1.);
}

#[test]
fn a_text_never_hides_a_flash() {
    let dots: Vec<_> = (0..8)
        .flat_map(|_| {
            (0..5).map(|row| json!({"text": ".".repeat(8), "at": [80, row * 20 + 10], "size": 20}))
        })
        .collect();
    let with = |more: Value| {
        let mut all = vec![more];
        all.extend(dots.clone());
        layer(shapes(json!(all)), Vec::new(), true)
    };
    let nothing = json!({"rect": [0, 0, 0, 0]});
    let changes = changes(50, with(nothing), with(json!({"rect": [0, 0, 160, 100]})));
    assert!(changes.len() <= 41, "{changes:?}");
    // One that turns from bright to dark on gray flashes too.
    let text = |color: &str| {
        let rows = (0..5).map(|row| json!({"text": "█".repeat(9), "at": [80, row * 20 + 10], "size": 20, "color": color}));
        let gray = json!({"rect": [0, 0, 160, 100], "color": "#bbbbbb"});
        layer(
            shapes(std::iter::once(gray).chain(rows).collect()),
            Vec::new(),
            true,
        )
    };
    let changes = self::changes(50, text("#ffffff"), text("#000000"));
    assert!(changes.len() <= 41, "{changes:?}");
}

#[test]
fn a_bright_thing_behind_the_title_does_not_darken_the_lyrics() {
    let moon = shapes(json!([{"circle": [120, 15, 6]}]));
    let moon = || wanted(vec![layer(moon.clone(), Vec::new(), true)]);
    let title = |lyrics: &Lyrics| Words {
        top: Some([40., 0., 130., 20.]),
        ..in_the_middle(lyrics)
    };
    let mut look = Look::default();
    let shown = look.follow(moon(), title, BEARABLE, ms(0));
    assert_eq!(shown.shaded[0].1, 0.);
    assert!(shown.shaded[1].1 > 0.5);
    // It goes with the title.
    let shown = look.follow(moon(), in_the_middle, BEARABLE, ms(1000));
    assert_eq!(shown.shaded[1], (None, 0.));
    assert_eq!(look.shown().shaded[1], (None, 0.));
}
