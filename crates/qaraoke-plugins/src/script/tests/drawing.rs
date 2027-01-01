//! The small picture, what is held back, and the darkness behind the lyrics.

use serde_json::{Value, json};

use super::{
    outline::corners,
    pictures::{shapes, upright},
    small::{Budget, COLUMNS, Points, ROWS, Small},
    *,
};
use crate::{linear, luminance};

const WIDTH: f32 = 160.;
const NIGHT: Rgb = [0.04, 0.04, 0.07];
/// What the darkest text of our themes bears.
const BEARABLE: f32 = 0.035;
const NO_IMAGES: &[Copies] = &[];

/// 1280 x 800 pixels.
pub const SCREEN: Screen = Screen {
    width: WIDTH,
    pixel: 0.125,
};

pub fn empty(below: Rgb) -> Small {
    Small::new(below, SCREEN, Points::new(0))
}

fn drawn_on(picture: &Picture, images: &[Copies], below: Rgb) -> Small {
    let mut small = empty(below);
    let shapes = picture.at(Moment::default());
    small.put_on(&shapes, images, &mut Budget::new(100.), 1);
    small
}

/// The mean light of the screen, with white shapes on black.
fn covered(all: Value) -> f32 {
    let seen = drawn_on(&shapes(all), NO_IMAGES, [0.; 3]).seen(&[]);
    seen.iter().map(|seen| seen.ways[0][0]).sum::<f32>() / seen.len() as f32
}

#[track_caller]
fn assert_near(one: f32, other: f32) {
    assert!((one - other).abs() < 0.01, "{one} is not {other}");
}

#[test]
fn each_shape_covers_what_it_covers_on_the_screen() {
    assert_eq!(covered(json!([{"rect": [0, 0, 160, 100]}])), 1.);
    assert_eq!(covered(json!([{"rect": [-50, -50, 300, 300]}])), 1.);
    assert_near(covered(json!([{"rect": [40, 25, 80, 50]}])), 0.25);
    for outside in [
        [160, 0, 50, 100],
        [-50, 0, 50, 100],
        [0, 100, 160, 50],
        [0, -50, 160, 50],
    ] {
        assert_eq!(covered(json!([{"rect": outside}])), 0., "{outside:?}");
    }
    let circle = std::f32::consts::PI * 30. * 30. / 16_000.;
    assert_near(covered(json!([{"circle": [80, 50, 30]}])), circle);
    assert_near(
        covered(json!([{"path": [[0, 0], [160, 0], [0, 100]]}])),
        0.5,
    );
    let ring = json!([{"path": [
        [40, 20], [120, 20], [120, 80], [40, 80], [40, 20], [60, 35], [100, 35], [100, 65], [60, 65], [60, 35],
    ]}]);
    assert_near(covered(ring), (80. * 60. - 40. * 30.) / 16_000.);
}

/// Each point against what a formula says about it.
#[test]
fn every_point_is_on_the_right_side_of_each_edge() {
    let half = drawn_on(
        &shapes(json!([{"rect": [0, 0, 80, 50]}])),
        NO_IMAGES,
        [0.; 3],
    );
    for row in 0..ROWS {
        for column in 0..COLUMNS {
            let is_inside = column < COLUMNS / 2 && row < ROWS / 2;
            let expected = [f32::from(u8::from(is_inside)); 3];
            assert_eq!(half.color(column, row, 0), expected, "{column} {row}");
        }
    }
    let count = |round: f32| covered(json!([{"rect": [30, 0, 100, 100], "round": round}]));
    let corners = |round: f32| (4. - std::f32::consts::PI) * round * round / 16_000.;
    for round in [0., 20., 50.] {
        assert_near(count(round), 10_000. / 16_000. - corners(round));
    }
    // A long pill, in each direction, with the ends of a circle.
    let pill = std::f32::consts::PI * 900. / 16_000.;
    assert_near(
        covered(json!([{"rect": [10, 20, 140, 60], "round": 100}])),
        80. * 60. / 16_000. + pill,
    );
    assert_near(
        covered(json!([{"rect": [50, 5, 60, 90], "round": 100}])),
        30. * 60. / 16_000. + pill,
    );
}

#[test]
fn what_lies_side_by_side_is_not_what_lies_on_each_other() {
    let stripes = |step: f32| -> Vec<_> {
        (0..144)
            .map(|at| json!({"rect": [at as f32 * step, 0, 160. / 144., 100]}))
            .collect()
    };
    assert_eq!(covered(json!(stripes(160. / 144.))), 1.);
    assert!(covered(json!(stripes(0.))) < 0.02);
}

#[test]
fn nothing_hides_between_the_points() {
    let flat: Vec<_> = (0..72)
        .map(|row| json!({"rect": [0, row as f32 * 100. / 72. + 0.05, 160, 0.6]}))
        .collect();
    assert_near(covered(json!(flat)), 0.6 * 0.72);
    let high: Vec<_> = (0..128)
        .map(|column| json!({"rect": [column as f32 * 1.25 + 0.1, 0, 0.5, 100]}))
        .collect();
    assert_near(covered(json!(high)), 0.4);
    // Teeth of a comb.
    let mut points = vec![json!([0, 0])];
    for tooth in 0..24 {
        let y = tooth as f32 * 100. / 24.;
        points.extend(
            [
                [0.1, y + 0.05],
                [160., y + 0.05],
                [160., y + 1.],
                [0.1, y + 1.],
            ]
            .map(|it| json!(it)),
        );
    }
    points.push(json!([0, 100]));
    assert_near(covered(json!([{"path": points}])), 0.95 * 0.24);
}

/// The graphics card mixes red, green and blue as they are written, and not their light.
#[test]
fn what_can_be_seen_through_is_mixed_as_on_the_screen() {
    let whole =
        |color: &str, alpha: f32| json!({"rect": [0, 0, 160, 100], "color": color, "alpha": alpha});
    let color = |all: Value| drawn_on(&shapes(all), NO_IMAGES, [0.; 3]).color(64, 36, 0);
    assert_eq!(color(json!([whole("#ffffff", 0.5)])), [0.5; 3]);
    assert_eq!(
        color(json!([whole("#ffffff", 1.), whole("#000000", 0.25)])),
        [0.75; 3]
    );
    assert_eq!(
        color(json!([whole("#ff0000", 1.), whole("#0000ff", 0.25)])),
        [0.75, 0., 0.25]
    );
    // What lies on it hides it.
    assert_eq!(
        color(json!([whole("#ffffff", 1.), whole("#000000", 1.)])),
        [0.; 3]
    );
}

/// An image in blue, green, red and alpha.
fn image(width: usize, pixels: impl IntoIterator<Item = [u8; 4]>) -> ImagePixels {
    let bytes: Vec<u8> = pixels.into_iter().flatten().collect();
    ImagePixels::new(width, Arc::new(bytes)).unwrap()
}

/// The same without smaller copies.
fn alone(image: ImagePixels) -> Copies {
    Copies::new(vec![image]).unwrap()
}

#[test]
fn an_image_is_drawn_pixel_by_pixel() {
    // Near the corners, where nothing is mixed.
    let four = image(
        2,
        [
            [255, 0, 0, 255],
            [0, 255, 0, 255],
            [0, 0, 255, 255],
            [255, 255, 255, 0],
        ],
    );
    let picture = shapes(json!([{"image": "cat.png", "at": [40, 20, 80, 60], "alpha": 0.5}]));
    let small = drawn_on(&picture, &[alone(four)], [0.; 3]);
    let colors = [[36, 20], [90, 20], [36, 50], [90, 50], [10, 20], [110, 50]];
    let colors = colors.map(|[column, row]| small.color(column, row, 0));
    let expected = [
        [0., 0., 0.5],
        [0., 0.5, 0.],
        [0.5, 0., 0.],
        [0.; 3],
        [0.; 3],
        [0.; 3],
    ];
    assert_eq!(colors, expected);
}

#[test]
fn the_edge_of_an_image_is_its_last_pixel() {
    let two = image(1, [[255, 0, 0, 255], [0, 255, 0, 255]]);
    assert_eq!(two.at([0., 0.]), ([0., 0., 1.], 1.));
    assert_eq!(two.at([1., 1.]), ([0., 1., 0.], 1.));
}

#[test]
fn a_pixel_of_an_image_is_where_a_rectangle_of_its_size_is() {
    let is_white = |column: usize| column % 2 == 1;
    let columns = (0..400).map(|column| [[0, 0, 0, 255], [255; 4]][usize::from(is_white(column))]);
    let striped = shapes(json!([{"image": "cat.png", "at": [0, 0, 50, 100]}]));
    let striped = drawn_on(&striped, &[alone(image(400, columns))], [0.; 3]);
    let columns = (0..400).filter(|column| is_white(*column));
    let rects = columns.map(|column| json!({"rect": [column as f32 * 0.125, 0, 0.125, 100]}));
    let rects = drawn_on(&shapes(rects.collect()), NO_IMAGES, [0.; 3]);
    for (row, column) in (0..ROWS).flat_map(|row| (0..COLUMNS).map(move |column| (row, column))) {
        let colors = [&striped, &rects].map(|small| small.color(column, row, 0));
        assert_near(colors[0][0], colors[1][0]);
    }
}

#[test]
fn only_a_whole_image_is_one() {
    let is_there =
        |width: usize, bytes: usize| ImagePixels::new(width, Arc::new(vec![0_u8; bytes])).is_some();
    assert!(is_there(2, 8) && is_there(2, 16) && is_there(1, 4));
    assert!(!is_there(2, 12) && !is_there(2, 0) && !is_there(0, 8) && !is_there(2, 9));
}

#[test]
fn a_point_has_a_colour_for_every_choice_of_its_texts() {
    let text = |color: &str| json!({"text": "aaaaaaaa", "at": [80, 50], "size": 20, "color": color, "alpha": 0.5});
    let ways = |all: Value| {
        let small = drawn_on(&shapes(all), NO_IMAGES, [0.; 3]);
        [0, 1, 2, 3].map(|way| small.color(64, 36, way)[0])
    };
    assert_eq!(ways(json!([])), [0.; 4]);
    assert_eq!(ways(json!([text("#ffffff")])), [0., 0.5, 0., 0.5]);
    assert_eq!(
        ways(json!([text("#ffffff"), text("#000000")])),
        [0., 0.5, 0., 0.25]
    );
    let over = json!({"rect": [0, 0, 160, 100], "alpha": 0.5});
    assert_eq!(
        ways(json!([text("#ffffff"), text("#000000"), over])),
        [0.5, 0.75, 0.5, 0.625]
    );
    // A third one is not drawn there, and beside the others it is.
    let drawn = |third: [i32; 2]| {
        let small = json!({"text": "a", "at": third, "size": 20});
        let picture =
            shapes(json!([text("#ffffff"), text("#ffffff"), small, {"rect": [0, 0, 1, 1]}]));
        empty([0.; 3]).put_on(
            &picture.at(Moment::default()),
            NO_IMAGES,
            &mut Budget::new(1.),
            1,
        )
    };
    assert_eq!(drawn([80, 50]), [0, 1, 3]);
    assert_eq!(drawn([80, 10]), [0, 1, 2, 3]);
}

#[test]
fn the_brightest_point_of_a_part_of_the_screen_is_known() {
    let small = drawn_on(&shapes(json!([{"circle": [80, 50, 3]}])), NO_IMAGES, NIGHT);
    let night = luminance(NIGHT.map(linear));
    assert_eq!(small.brightest([70., 40., 90., 60.]), 1.);
    assert_eq!(small.brightest([79., 49., 80., 50.]), 1.);
    for beside in [
        [0., 0., 60., 100.],
        [100., 0., 160., 100.],
        [0., 0., 160., 40.],
        [0., 60., 160., 100.],
    ] {
        assert!((small.brightest(beside) - night).abs() < 1e-3, "{beside:?}");
    }
    // The gaps between dark letters stay bright, and bright letters are seen.
    let text =
        |color: &str| json!({"text": "aaaaaaaa", "at": [80, 50], "size": 20, "color": color});
    let on_white = shapes(json!([{"rect": [0, 0, 160, 100]}, text("#000000")]));
    let on_black = shapes(json!([text("#ffffff"), text("#000000")]));
    for picture in [on_white, on_black] {
        let small = drawn_on(&picture, NO_IMAGES, [0.; 3]);
        assert_eq!(small.brightest([70., 40., 90., 60.]), 1.);
    }
}

#[test]
fn a_saturated_red_is_a_signal_of_its_own() {
    let red = |color: &str| {
        let picture = shapes(json!([{"rect": [0, 0, 160, 100], "color": color}]));
        drawn_on(&picture, NO_IMAGES, [0.; 3]).seen(&[])[0].ways[0][1]
    };
    assert_eq!(red("#ff0000"), 1.);
    assert!((red("#800000") - 0.2159).abs() < 1e-3);
    for none in [
        "#000000", "#ffffff", "#008e8e", "#00ff00", "#ff8a00", "#ff0089",
    ] {
        assert_eq!(red(none), 0., "{none}");
    }
    let strength = 1. - linear(f32::from(0x55_u8) / 255.) - linear(f32::from(0x40_u8) / 255.);
    assert!((red("#ff5540") - strength).abs() < 1e-3);
    // Just four fifths of its light are red.
    assert!(red("#ff8800") > 0.7);
}

#[test]
fn a_dark_place_takes_light_only_where_it_is() {
    let white = drawn_on(&shapes(json!([])), NO_IMAGES, [1.; 3]);
    let half: Area = [0., 0., 80., 50.];
    let seen = white.seen(&[
        (Some(half), 0.5),
        (None, 1.),
        (Some([0., 0., 160., 25.]), 1.),
    ]);
    let light = |column: usize, row: usize| seen[row * COLUMNS + column].ways[3][0];
    assert_eq!([light(10, 10), light(100, 10)], [0., 0.]);
    assert!((light(10, 30) - linear(0.5)).abs() < 0.003);
    assert_eq!([light(100, 30), light(10, 50)], [1., 1.]);
}

/// Which shapes of each script are drawn at a moment.
fn numbers(room: f32, pictures: &[Picture]) -> Vec<Vec<usize>> {
    let mut budget = Budget::new(room);
    let mut small = empty([0.; 3]);
    let moment = Moment {
        at: ms(50),
        is_still: false,
    };
    let drawn = |(number, picture): (usize, &Picture)| {
        let coming = pictures.len() - number;
        small.put_on(&picture.at(moment), NO_IMAGES, &mut budget, coming)
    };
    pictures.iter().enumerate().map(drawn).collect()
}

fn counts(room: f32, pictures: &[Picture]) -> Vec<usize> {
    numbers(room, pictures).iter().map(Vec::len).collect()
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
    corners.extend((0..21).map(|corner| json!([0, 100 - corner])));
    assert_eq!(counts(1., &[many(json!({"path": corners}), 100)]), [2]);
    // A rectangle that turns is drawn as one.
    let turned =
        json!({"rect": [-200, -200, 600, 600], "move": {"turn": 45, "over": 50, "again": "back"}});
    assert_eq!(counts(1., &[many(turned, 500)]), [6]);
    // The smallest one takes something too: 0.003 of the 10 screens.
    let tiny = || many(json!({"rect": [1, 1, 0.125, 5]}), 500);
    assert_eq!(counts(0.0301, &[tiny()]), [100]);
    // What is outside of the screen, or has no size, is left out and costs nothing.
    let nowhere = [
        json!({"rect": [200, 0, 300, 300]}),
        json!({"rect": [-20, 0, 20, 30]}),
        json!({"rect": [0, 100, 9, 9]}),
        json!({"rect": [0, -9, 9, 9]}),
        json!({"rect": [5, 5, 0, 9]}),
        json!({"circle": [5, 5, 0]}),
    ];
    let mut all = vec![json!({"rect": [-9, -9, 300, 300]})];
    all.extend(nowhere);
    all.push(json!({"rect": [-9, -9, 300, 300]}));
    assert_eq!(numbers(0.2, &[shapes(json!(all))]), [[0, 7]]);
}

fn layer(picture: Picture, images: Vec<Copies>, has_lyrics: bool) -> Layer {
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
        screen: SCREEN,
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

/// How often one of these takes the place of the other in two seconds, when they come in turn every so many ms.
fn changes(every: u64, one: &Layer, other: &Layer) -> usize {
    let mut look = Look::new(0);
    let (mut changes, mut last) = (0, false);
    for at in (0..2000).step_by(25) {
        let is_other = at / every % 2 == 1;
        let now = if is_other { other } else { one };
        let words = |_: &Lyrics| Words::default();
        let shown = look.follow(wanted(vec![now.clone()]), words, BEARABLE, ms(at));
        let shows_other = Arc::ptr_eq(&shown.layers[0].picture, &other.picture);
        assert_eq!(shown.is_held, shows_other != is_other);
        changes += usize::from(shows_other != last);
        last = shows_other;
    }
    changes
}

/// Pairs that would flash over most of the screen.
fn flashes() -> Vec<(&'static str, Layer, Layer)> {
    let bright = |all: Value| layer(shapes(all), Vec::new(), true);
    let dark = || bright(json!([]));
    let whole =
        |color: &str, alpha: f32| json!({"rect": [0, 0, 160, 100], "color": color, "alpha": alpha});
    let mut tiles = Vec::new();
    for x in 0..20 {
        for y in 0..20 {
            tiles.push(json!({"rect": [x * 8, y * 5, 5.4, 4.8]}));
        }
    }
    let texts = |text: &str, color: &str, alpha: f32| -> Vec<Value> {
        // As many as cover the screen, and no two of them on each other.
        let row = |row: i32| {
            json!({
                "text": text.repeat(8), "at": [80, row * 30 + 20], "size": 20, "color": color, "alpha": alpha,
            })
        };
        (0..3).map(row).collect()
    };
    let both = |one: Vec<Value>, other: Vec<Value>| bright(json!([one, other].concat()));
    let stripes = |step: f32| -> Value {
        (0..144)
            .map(|at| json!({"rect": [at as f32 * step, 0, 160. / 144., 100]}))
            .collect()
    };
    let halves = |is_left_bright: bool| {
        let light = move |at: usize| {
            if (at % 64 < 32) == is_left_bright {
                255
            } else {
                0
            }
        };
        let pixels = (0..64 * 36).map(move |at| [light(at), light(at), light(at), 255]);
        let whole = json!([{"image": "cat.png", "at": [0, 0, 160, 100]}]);
        layer(shapes(whole), vec![alone(image(64, pixels))], true)
    };
    let corner =
        |size: f32| json!([{"rect": [-size, -size, size * 1.2, size * 1.2], "round": size / 2.}]);
    let pill = json!([{"rect": [0, 0, 160, 100], "round": 100}]);
    vec![
        ("one", dark(), bright(json!([whole("#ffffff", 1.)]))),
        ("small ones", dark(), bright(json!(tiles))),
        ("letters", dark(), bright(json!(texts("█", "#ffffff", 1.)))),
        ("an image", halves(true), halves(false)),
        (
            "black letters over white ones",
            both(texts("█", "#ffffff", 1.), texts("█", "#000000", 0.)),
            both(texts("█", "#ffffff", 1.), texts("█", "#000000", 1.)),
        ),
        (
            "white letters under black dots",
            both(texts("█", "#ffffff", 0.), texts(".", "#000000", 1.)),
            both(texts("█", "#ffffff", 1.), texts(".", "#000000", 1.)),
        ),
        (
            "all of it under dots",
            both(vec![], texts(".", "#000000", 1.)),
            both(vec![whole("#ffffff", 1.)], texts(".", "#000000", 1.)),
        ),
        ("stripes", bright(stripes(160. / 144.)), bright(stripes(0.))),
        ("a pill", dark(), bright(pill)),
        ("a round corner", bright(corner(1.)), bright(corner(1000.))),
        (
            "gray over half white",
            bright(json!([whole("#ffffff", 0.5)])),
            bright(json!([whole("#ffffff", 0.5), whole("#bbbbbb", 1.)])),
        ),
        (
            "red and a blue that is as bright",
            bright(json!([whole("#ff0000", 1.)])),
            bright(json!([whole("#008e8e", 1.)])),
        ),
    ]
}

#[test]
fn nothing_large_flashes_whatever_it_is_made_of() {
    for (name, one, other) in flashes() {
        // There and back each second is allowed.
        assert_eq!(changes(500, &one, &other), 3, "{name}");
        for every in [100, 50, 25] {
            let changes = changes(every, &one, &other);
            // Two times brighter in a second, and darker again after each.
            assert!((2..=10).contains(&changes), "{name} {every}: {changes}");
        }
    }
    let small = layer(shapes(json!([{"rect": [0, 0, 25, 24]}])), Vec::new(), true);
    let dark = layer(shapes(json!([])), Vec::new(), true);
    assert_eq!(changes(50, &dark, &small), 39);
}

#[test]
fn it_is_dark_behind_the_words_where_a_script_is_bright() {
    let white = json!([{"rect": [0, 0, 160, 100]}]);
    let mut look = Look::new(0);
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
    let corner = json!([{"rect": [0, 0, 5, 5]}]);
    let shown = look.follow(bright(&corner), in_the_middle, BEARABLE, ms(2000));
    assert_eq!(shown.shaded[0].1, shade);
    look.begin_song();
    let shown = look.follow(bright(&corner), in_the_middle, BEARABLE, ms(3000));
    assert_eq!(shown.shaded[0].1, 0.);
    // Nothing of the script is drawn any more, so nothing has to be dark.
    look.follow(bright(&white), in_the_middle, BEARABLE, ms(3100));
    assert!(look.shown().shaded[0].1 > 0.);
    look.follow(bright(&json!([])), in_the_middle, BEARABLE, ms(3700));
    assert_eq!(look.shown().shaded[0].1, 0.);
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
        // And not much darker than that.
        assert!(left >= bright.min(BEARABLE / 2.), "{value}: {left}");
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
    let mut look = Look::new(0);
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
    let mut look = Look::new(0);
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
fn a_color_that_can_just_be_read_is_taken() {
    let usual = [[1., 0.7, 0.1], [0.96, 0.95, 1.]];
    let sung = |gray: f32| {
        let lyrics = Lyrics {
            sung: Some([gray; 3]),
            ..Lyrics::default()
        };
        look::colors(&lyrics, usual, BEARABLE)[0]
    };
    assert_eq!(sung(0.6), usual[0]);
    assert_eq!(sung(0.63), [0.63; 3]);
}

#[test]
fn a_bright_thing_behind_the_title_does_not_darken_the_lyrics() {
    let moon = shapes(json!([{"circle": [120, 15, 6]}]));
    let moon = || wanted(vec![layer(moon.clone(), Vec::new(), true)]);
    let title = |lyrics: &Lyrics| Words {
        top: Some([40., 0., 130., 20.]),
        ..in_the_middle(lyrics)
    };
    let mut look = Look::new(0);
    let shown = look.follow(moon(), title, BEARABLE, ms(0));
    assert_eq!(shown.shaded[0].1, 0.);
    assert!(shown.shaded[1].1 > 0.5);
    // It goes with the title.
    let shown = look.follow(moon(), in_the_middle, BEARABLE, ms(1000));
    assert_eq!(shown.shaded[1], (None, 0.));
    assert_eq!(look.shown().shaded[1], (None, 0.));
}

#[test]
fn a_round_corner_has_points_around_its_middle() {
    let near = |one: Point, other: Point| {
        assert!(
            (one[0] - other[0]).abs() < 1e-4 && (one[1] - other[1]).abs() < 1e-4,
            "{one:?} {other:?}"
        );
    };
    let points = corners([10., 20., 30., 16.], 4.);
    assert_eq!(points.len(), 20);
    let part = 4. - 8_f32.sqrt();
    let expected = [
        [[10., 24.], [10. + part, 20. + part], [14., 20.]],
        [[36., 20.], [40. - part, 20. + part], [40., 24.]],
        [[40., 32.], [40. - part, 36. - part], [36., 36.]],
        [[14., 36.], [10. + part, 36. - part], [10., 32.]],
    ];
    for (points, expected) in points.chunks(5).zip(expected) {
        for (at, expected) in [0, 2, 4].into_iter().zip(expected) {
            near(points[at], expected);
        }
    }
    assert_eq!(
        corners([1., 2., 3., 4.], 0.),
        [[1., 2.], [4., 2.], [4., 6.], [1., 6.]]
    );
}

#[test]
fn each_shape_has_its_outline() {
    let grown = |shape: Value| {
        let mut shape = shape;
        shape["move"] = json!({"grow": 2, "over": 50});
        let picture = shapes(json!([shape]));
        let moment = |at| Moment {
            at: ms(at),
            is_still: false,
        };
        [0, 50].map(|at| picture.at(moment(at))[0].outline(&SCREEN).unwrap())
    };
    let image = grown(json!({"image": "cat.png", "at": [10, 20, 30, 40]}));
    assert_eq!(
        image,
        [[10., 20., 40., 60.], [-5., 0., 55., 80.]].map(upright)
    );
    // It never gets larger than 800.
    let image = grown(json!({"image": "cat.png", "at": [0, 0, 1000, 600]}));
    assert_eq!(
        image,
        [[100., 0., 900., 600.], [100., -100., 900., 700.]].map(upright)
    );
    let text = grown(json!({"text": "กข", "at": [50, 40], "size": 10}));
    assert_eq!(
        text,
        [[40., 32.5, 60., 47.5], [30., 25., 70., 55.]].map(upright)
    );
    // What is outside of the screen is cut off.
    let rect = grown(json!({"rect": [10, 20, 30, 40]}));
    assert_eq!(
        rect,
        [[10., 20., 40., 60.], [0., 0., 55., 80.]].map(upright)
    );
    let circle = grown(json!({"circle": [10, 20, 3]}));
    let expected = [([7., 17., 13., 23.], 3.), ([4., 14., 16., 26.], 6.)];
    assert_eq!(
        circle,
        expected.map(|(area, round)| Outline::Rect { area, round })
    );
    let round = grown(json!({"rect": [10, 20, 30, 40], "round": 4}));
    let expected = [([10., 20., 40., 60.], 4.), ([-5., 0., 55., 80.], 8.)];
    assert_eq!(
        round,
        expected.map(|(area, round)| Outline::Rect { area, round })
    );
}

#[test]
fn a_budget_knows_what_was_used_of_it() {
    let used = |room: f32, count: usize| {
        let mut budget = Budget::new(room);
        let whole = shapes(json!(vec![json!({"rect": [0, 0, 160, 100]}); count]));
        let shapes = whole.at(Moment::default());
        empty([0.; 3]).put_on(&shapes, NO_IMAGES, &mut budget, 1);
        budget.used(room)
    };
    assert_near(used(1., 0), 0.);
    assert_near(used(1., 3), 0.3);
    assert_near(used(0.5, 3), 0.3);
    assert_near(used(0.5, 9), 0.5);
}

#[test]
fn two_scripts_share_a_frame() {
    let many = || {
        let whole = json!({"rect": [0, 0, 160, 100]});
        layer(shapes(json!(vec![whole; 9])), Vec::new(), false)
    };
    let mut look = Look::new(0);
    let shown = look.follow(
        wanted(vec![many(), many()]),
        |_| Words::default(),
        BEARABLE,
        ms(0),
    );
    assert_eq!(shown.drawn, [[0, 1, 2, 3, 4], [0, 1, 2, 3, 4]]);
    let points = shown.points();
    assert_eq!(points.len(), COLUMNS * ROWS);
    for (number, ([x, y], color)) in points.into_iter().enumerate() {
        let place = [(x / 1.25) as usize, (y * 0.72) as usize];
        assert_eq!(place, [number % COLUMNS, number / COLUMNS]);
        assert_eq!(color, [1.; 3]);
    }
    assert_eq!(look.shown().layers.len(), 2);
}

/// How many shapes are left after so many slow frames.
fn left_after_slow_frames(all: &Value, words: fn(&Lyrics) -> Words) -> usize {
    let mut look = Look::new(0);
    let picture = layer(shapes(all.clone()), Vec::new(), true);
    let mut left = 0;
    for frame in 0..4 {
        let wanted = Wanted {
            is_moving: true,
            ..wanted(vec![picture.clone()])
        };
        left = look.follow(wanted, words, BEARABLE, ms(frame * 100)).drawn[0].len();
    }
    left
}

#[test]
fn a_dark_place_counts_as_something_that_is_drawn() {
    // It is bright behind the words, which take a quarter of the screen.
    let dot = json!([{"circle": [80, 50, 3]}]);
    assert_eq!(left_after_slow_frames(&dot, in_the_middle), 0);
    // So little alone is not what makes a computer slow.
    assert_eq!(left_after_slow_frames(&dot, |_| Words::default()), 1);
    let beside = json!([{"circle": [80, 95, 3]}]);
    assert_eq!(left_after_slow_frames(&beside, in_the_middle), 1);
    let small = empty(NIGHT);
    assert_eq!(small.part([40., 20., 120., 70.]), 0.25);
    assert_eq!(Budget::part(5.), 0.5);
}

/// How many of the frames of two seconds are held, 50 in a second.
fn held(all: &Value, seed: u64) -> usize {
    let mut look = Look::new(seed);
    let one = layer(shapes(all.clone()), Vec::new(), true);
    let frames = (0..2000).step_by(20).map(|at| {
        let wanted = Wanted {
            moment: Moment {
                at: ms(at),
                is_still: false,
            },
            ..wanted(vec![one.clone()])
        };
        look.follow(wanted, |_| Words::default(), BEARABLE, ms(at))
            .is_held
    });
    frames.filter(|is_held| *is_held).count()
}

/// Stripes in so many groups. Each group is bright twice in a second, and one after the other.
fn in_turns(groups: usize, stripes: usize) -> Value {
    let high = 5000. / groups as f32 - 100.;
    let wide = 160. / stripes as f32;
    let stripe = |number: usize| {
        let group = (number % groups) as f32 / groups as f32;
        json!({
            "rect": [number as f32 * wide, -high - 10_000. * group, wide, high],
            "move": {"by": [0, 10_000], "over": 540, "again": true},
        })
    };
    (0..stripes).map(stripe).collect()
}

/// No point gets brighter more than twice in a second, but all of them together do.
#[test]
fn lamps_that_take_turns_flash_together() {
    // From stripes that are finer than a tile to those that are as wide as a block.
    for (seed, groups, stripes) in [(0, 2, 24), (1, 4, 48), (2, 4, 160), (3, 3, 9), (4, 4, 4)] {
        let held = held(&in_turns(groups, stripes), seed);
        assert!(held > 10, "{groups} groups in {stripes}: {held}");
    }
    assert_eq!(held(&in_turns(1, 24), 0), 0, "each of them alone");
}

/// The points lie anywhere, so their light is not quite the one of the picture. That holds nobody back.
#[test]
fn what_goes_by_slowly_is_never_held() {
    for (seed, wide, speed) in [(0, 20., 20.), (1, 10., 10.), (2, 5., 5.), (3, 2., 2.)] {
        let stripe = |number: i32| json!({"rect": [number as f32 * wide, 0, wide / 2., 100]});
        let all: Vec<_> = (0..90).map(stripe).collect();
        let by = [-speed * 2., 0.];
        let goes = json!([{"group": all, "move": {"by": by, "over": 2000}}]);
        assert_eq!(held(&goes, seed), 0, "{wide} at {speed}");
    }
}

#[test]
fn a_text_that_changes_can_flash_and_one_that_moves_slowly_cannot() {
    let rows = |text: &str, x: f32| -> Vec<Value> {
        let row = |row: i32| json!({"text": text.repeat(8), "at": [x, row * 30 + 20], "size": 20});
        (0..3).map(row).collect()
    };
    let one = |text: &str, x: f32| layer(shapes(json!(rows(text, x))), Vec::new(), true);
    // The place of both is the same, and nobody knows what is in it.
    assert!(changes(100, &one("█", 80.), &one(" ", 80.)) <= 10);
    assert!(changes(100, &one("a", 80.), &one("a", 95.)) <= 10);
    assert_eq!(changes(100, &one("a", 80.), &one("a", 85.)), 19);
    let goes = |count: usize, by: f32| {
        let group =
            json!([{"group": rows("a", 60.)[..count], "move": {"by": [by, 0], "over": 2000}}]);
        held(&group, 0)
    };
    // Half of a letter is 10, and it may go that far twice in a second.
    assert_eq!(goes(1, 30.), 0);
    assert!(goes(3, 200.) > 10);
}

/// The page says how fast a text may go, whatever its size.
#[test]
fn credits_that_go_half_their_size_in_a_second_are_never_held() {
    let credits = |size: f32, speed: f32| {
        let line = |row: i32| json!({"text": "ก".repeat(30), "at": [80, 40. + row as f32 * size * 1.5], "size": size});
        let lines: Vec<_> = (0..12).map(line).collect();
        json!([{"group": lines, "move": {"by": [0, -speed * 2.], "over": 2000}}])
    };
    // These are sizes that a text is drawn in.
    for (seed, size) in [(0, 2.), (1, 4.), (2, 8.)] {
        assert_eq!(held(&credits(size, size * 0.5), seed), 0, "{size}");
        assert!(held(&credits(size, size * 1.75), seed) > 10, "{size}");
    }
    // One line takes less than a quarter of the height of a block.
    let line = json!({
        "text": "a".repeat(40), "at": [80, 40], "size": 6.8, "move": {"by": [90, 0], "over": 2000},
    });
    assert_eq!(held(&json!([line]), 0), 0);
}

/// Each row goes half a letter farther twice in a second, and a quarter of a second after the other one.
#[test]
fn texts_that_move_in_turn_do_not_flash_together() {
    let row = |row: i32| {
        json!({
            "text": "a".repeat(20), "at": [80, 35 + row * 20], "size": 8,
            "move": {"by": [16, 0], "from": row * 250, "over": 2000},
        })
    };
    assert_eq!(held(&json!([row(0), row(1)]), 0), 0);
}

/// Each of them changes only once, and nobody knows how much of its place gets bright with that.
#[test]
fn texts_that_change_in_turn_flash_together() {
    let is_held = |first: &str, second: &str| {
        let mut look = Look::new(0);
        let frames = [(0, "a", "a"), (1000, first, "a"), (1200, first, second)];
        let held = frames.map(|(at, one, other)| {
            let row =
                |text: &str, y: f32| json!({"text": text.repeat(16), "at": [80, y], "size": 10});
            let both = layer(
                shapes(json!([row(one, 30.), row(other, 50.)])),
                Vec::new(),
                true,
            );
            let words = |_: &Lyrics| Words::default();
            look.follow(wanted(vec![both]), words, BEARABLE, ms(at))
                .is_held
        });
        held[2]
    };
    assert!(is_held("b", "b"));
    assert!(!is_held("b", "a"));
}

/// What the page says about scripts that go with the beat.
#[test]
fn a_pulse_of_the_whole_stage_is_held_above_120_beats() {
    let pulse = |shape: Value, every: f32| {
        let mut shape = shape;
        shape["color"] = json!("#a030ff");
        shape["move"] = json!({"alpha": 0.3, "over": every, "again": true});
        held(&json!([shape]), 0)
    };
    let whole = || json!({"rect": [0, 0, 160, 100]});
    let beat = 60_000. / 128.;
    assert_eq!(pulse(whole(), 500.), 0);
    assert!(pulse(whole(), beat) > 5);
    assert_eq!(pulse(whole(), beat * 2.), 0);
    assert_eq!(pulse(json!({"circle": [30, 30, 12]}), beat), 0);
}

/// Its letters jump when it is drawn in the next size, however little the text itself grows.
#[test]
fn a_long_text_between_two_sizes_cannot_flash() {
    let rows = |size: f32| {
        let text = "ab ".repeat(10);
        let row = |row: i32| json!({"text": text, "at": [80, row * 10 + 15], "size": size});
        layer(shapes((0..8).map(row).collect()), Vec::new(), true)
    };
    assert!(changes(100, &rows(4.75), &rows(4.76)) <= 10);
    assert_eq!(changes(100, &rows(4.76), &rows(4.9)), 19);
}

#[test]
fn a_text_is_another_one_after_half_a_letter() {
    let ink = |text: &str, at: [f32; 2], size: f32| {
        let picture = shapes(json!([{"text": text, "at": at, "size": size}]));
        let small = drawn_on(&picture, NO_IMAGES, [0.; 3]);
        small.inks()[0]
    };
    let first = ink("abcdefgh", [80., 50.], 10.);
    for (text, at, size, is_other) in [
        ("abcdefgh", [80., 50.], 10., false),
        ("abcdefgi", [80., 50.], 10., true),
        ("abcdefgh", [84., 46.], 10., false),
        ("abcdefgh", [86., 50.], 10., true),
        ("abcdefgh", [80., 44.], 10., true),
        // It is drawn in the next smaller size, and the one after 9.5 is 11.3. Then the letters at both ends go four times as far.
        ("abcdefgh", [80., 50.], 11., false),
        ("abcdefgh", [80., 50.], 12., true),
        ("abcdefgh", [76., 50.], 11., false),
        ("abcdefgh", [75., 50.], 11., true),
    ] {
        let other = ink(text, at, size);
        assert_eq!(other.is_other(&first), is_other, "{text} {at:?} {size}");
    }
    // The end of a short text does not go far, and exactly half a letter is not farther than that.
    let short = ink("ab", [80., 50.], 10.);
    assert!(!ink("ab", [80., 50.], 12.).is_other(&short));
    let even = ink("ab", [80., 50.], 8.);
    assert!(!ink("ab", [84., 50.], 8.).is_other(&even));
    // One that has grown is as large as it is drawn.
    let grown = shapes(json!([{
        "text": "abcdefgh", "at": [80, 50], "size": 5, "move": {"grow": 2, "over": 50, "from": -100},
    }]));
    let grown = drawn_on(&grown, NO_IMAGES, [0.; 3]).inks()[0];
    assert!(!grown.is_other(&first));
}

/// GPUI makes a whole row of pixels of a line that is much thinner, when it is at the right place.
#[test]
fn what_is_thinner_than_a_pixel_is_not_drawn() {
    let outline = |shape: Value| shapes(json!([shape])).at(Moment::default())[0].outline(&SCREEN);
    let thin = 0.12;
    for shape in [
        json!({"rect": [10, 10, 50, thin]}),
        json!({"rect": [10, 10, thin, 50]}),
        json!({"rect": [10, 10, 50, thin], "move": {"turn": 45, "over": 50, "from": -100}}),
        json!({"circle": [10, 10, 0.06]}),
        json!({"image": "cat.png", "at": [10, 10, thin, 50]}),
        json!({"path": [[10, 10], [60, 10], [60, 10.12]]}),
        json!({"path": [[10, 10], [10.12, 10], [10, 60]]}),
    ] {
        assert_eq!(outline(shape.clone()), None, "{shape}");
    }
    // One pixel is always one, wherever it is.
    for step in 0..20 {
        let at = 10. + step as f32 * 0.03;
        let Some(Outline::Rect { area, .. }) = outline(json!({"rect": [at, 5, 0.125, 5]})) else {
            panic!("nothing at {at}");
        };
        assert_eq!(area[2] - area[0], 0.125, "{at}");
        assert!((area[0] - at).abs() <= 0.0626, "{at}: {area:?}");
        assert_eq!(area[0] % 0.125, 0.);
    }
    let least = SCREEN.pixel * 0.99;
    let pixel = |[left, top]: [f32; 2]| {
        let area = [left, top, left + 0.125, top + 0.125];
        Some(Outline::Rect { area, round: 0. })
    };
    assert_eq!(
        outline(json!({"rect": [0, 0, least, least]})),
        pixel([0.; 2])
    );
    // Both of its edges are nearest to the same one.
    assert_eq!(
        outline(json!({"rect": [0.0625, 0.0625, 0.124, 0.124]})),
        pixel([0.125; 2])
    );
    // It is thick enough after it has grown.
    let turned = json!({"rect": [10, 10, 50, 0.1], "move": {"turn": 45, "grow": 2, "over": 50, "from": -100}});
    assert!(outline(turned).is_some());
}

#[test]
fn what_is_outside_of_the_screen_is_cut_off_and_corners_stay_round() {
    let outline = |shape: Value| shapes(json!([shape])).at(Moment::default())[0].outline(&SCREEN);
    let rect = |at: [f32; 4], round: f32| outline(json!({"rect": at, "round": round}));
    let is = |area: Area, round: f32| Some(Outline::Rect { area, round });
    assert_eq!(
        rect([-500., -500., 1000., 1000.], 0.),
        is([0., 0., 160., 100.], 0.)
    );
    // The round corners are far outside, and what is left of the sides is straight.
    let far = is([-20., -20., 180., 120.], 20.);
    assert_eq!(rect([-500., -500., 1000., 1000.], 20.), far);
    // Two of them are on the screen.
    assert_eq!(
        rect([-500., 10., 510., 40.], 20.),
        is([-30., 10., 10., 50.], 20.)
    );
    assert_eq!(
        rect([150., 10., 510., 40.], 20.),
        is([150., 10., 190., 50.], 20.)
    );
    let circle = outline(json!({"circle": [0, 0, 300]}));
    assert_eq!(circle, is([-300., -300., 300., 300.], 300.));
    // On whole pixels it is smaller, and then it is less round.
    let small = outline(json!({"circle": [0.1875, 0.1875, 0.1125]}));
    assert_eq!(small, is([0.125, 0.125, 0.25, 0.25], 0.0625));
    // An image keeps its place, because its pixels would go somewhere else.
    let image = outline(json!({"image": "cat.png", "at": [-100, -10, 200, 50]}));
    assert_eq!(image, is([-100., -10., 100., 40.], 0.));
    for outside in [
        json!({"image": "cat.png", "at": [160, 0, 20, 50]}),
        json!({"image": "cat.png", "at": [0, 100, 20, 50]}),
        json!({"image": "cat.png", "at": [-20, 0, 20, 50]}),
        json!({"image": "cat.png", "at": [0, -50, 20, 50]}),
        json!({"rect": [160, 0, 20, 50]}),
        json!({"rect": [0, 100, 20, 50]}),
        json!({"rect": [-20, 0, 20, 50]}),
        json!({"rect": [0, -50, 20, 50]}),
        json!({"path": [[170, 0], [190, 0], [190, 50]]}),
        json!({"path": [[160.5, 0], [190, 0], [190, 50]]}),
    ] {
        assert_eq!(outline(outside.clone()), None, "{outside}");
    }
    let Some(Outline::Path(points)) =
        outline(json!({"path": [[-900, -900], [900, -900], [0, 900]]}))
    else {
        panic!("it is on the screen");
    };
    assert!(
        points
            .iter()
            .all(|[x, y]| (-1. ..=161.).contains(x) && (-1. ..=101.).contains(y))
    );
}

#[test]
fn a_screen_knows_its_pixels() {
    let screen = Screen::new(1920., 1080.);
    assert!((screen.width - 177.78).abs() < 0.01);
    assert!((screen.pixel * 1080. - 100.).abs() < 0.001);
    assert_eq!(Screen::new(0., 0.).width, 0.);
}

/// Each half as large as the one before, in another gray.
fn grays(sizes: &[usize]) -> Copies {
    let copy = |(number, size): (usize, &usize)| {
        let gray = 50 * (number as u8 + 1);
        image(*size, vec![[gray, gray, gray, 255]; size * size])
    };
    Copies::new(sizes.iter().enumerate().map(copy).collect()).unwrap()
}

#[test]
fn an_image_that_is_shown_much_smaller_has_a_smaller_copy() {
    let copies = grays(&[64, 32, 16]);
    // A pixel is an eighth.
    let fitting =
        |wide: f32, high: f32| copies.fitting([10., 10., 10. + wide, 10. + high], &SCREEN);
    assert_eq!(fitting(8., 8.), 0);
    assert_eq!(fitting(100., 4.), 0);
    assert_eq!(fitting(100., 3.875), 1);
    assert_eq!(fitting(3.875, 100.), 1);
    assert_eq!(fitting(2., 2.), 1);
    assert_eq!(fitting(1.875, 2.), 2);
    assert_eq!(fitting(0.125, 0.125), 2);
    assert!(Copies::new(Vec::new()).is_none());
    // The guard looks at the same one.
    let shown = |size: f32| {
        let picture = shapes(json!([{"image": "cat.png", "at": [80, 50, size, size]}]));
        let images = [grays(&[2048, 64])];
        let small = drawn_on(&picture, &images, [0.; 3]);
        (small.color(65, 37, 0)[0] * 255.).round()
    };
    assert_eq!([shown(40.), shown(128.)], [100., 50.]);
}

#[test]
fn between_two_pixels_of_an_image_there_is_a_mix() {
    let two = image(2, [[0, 0, 0, 255], [200, 100, 50, 55]]);
    let ([red, green, blue], alpha) = two.at([0.5, 0.5]);
    let near = |one: f32, other: f32| (one * 255. - other).abs() < 0.01;
    assert!(near(red, 25.) && near(green, 50.) && near(blue, 100.) && near(alpha, 155.));
    let below = image(1, [[0; 4], [200; 4]]);
    assert!(near(below.at([0.5, 0.625]).1, 150.));
    // Outside there is the pixel at the edge.
    assert_eq!(two.at([1.5, 1.5]), two.at([0.75, 0.5]));
    assert_eq!(two.at([-0.5, -0.5]), two.at([0.25, 0.5]));
}

#[test]
fn the_points_are_other_ones_after_each_start() {
    let points = |seed: u64| Small::new([0.; 3], SCREEN, Points::new(seed)).points();
    assert_eq!(points(1), points(1));
    let same = points(1)
        .iter()
        .zip(points(2))
        .filter(|(one, other)| one.0 == other.0)
        .count();
    assert_eq!(same, 0);
}
