//! Draws shapes off screen, in a part of a window.

use gpui::{Render, WindowHandle, canvas, white};
use qaraoke_plugins::script::{Moment, Source};
use serde_json::{Value, json};

use super::*;
use crate::off_screen::OffScreenApp;

/// Shows a picture inside of a frame, with nothing around it but white.
struct Framed {
    /// Left, top, width and height.
    frame: [f32; 4],
    moment: Moment,
    picture: Picture,
    images: Vec<Images>,
    shapes: Shapes,
    letters: Letters,
    steps: usize,
}

const WINDOW: [f32; 2] = [400., 300.];
const FRAME: [f32; 4] = [100., 80., 200., 100.];

impl Render for Framed {
    fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let [left, top, width, height] = self.frame.map(px);
        let shapes = canvas(
            move |area, window, cx| {
                this.update(cx, |this, cx| {
                    let drawn = this.picture.at(this.moment);
                    let sheet = Sheet {
                        picture: &this.picture,
                        drawn: &drawn,
                        images: &this.images,
                        area,
                    };
                    let steps = this.shapes.prepare(&sheet, &mut this.letters, window, cx);
                    this.steps = steps.len();
                    steps
                })
            },
            |area, steps, window, cx| paint(steps, area, window, cx),
        );
        div()
            .size_full()
            .bg(white())
            .child(shapes.absolute().left(left).top(top).w(width).h(height))
    }
}

struct Shown {
    cx: OffScreenApp,
    window: WindowHandle<Framed>,
}

impl Shown {
    fn new() -> Self {
        let cx = OffScreenApp::new();
        cx.update(|cx| theme::load_font(cx));
        let red = image::RgbaImage::from_pixel(8, 8, image::Rgba([255, 0, 0, 255]));
        let images = vec![crate::plugins::with_copies(red).unwrap()];
        let [width, height] = WINDOW.map(px);
        let window = cx
            .open_headless_window(size(width, height), |_, cx| {
                cx.new(|_| Framed {
                    frame: FRAME,
                    moment: Moment::default(),
                    picture: Picture::default(),
                    images,
                    shapes: Shapes::default(),
                    letters: Letters::default(),
                    steps: 0,
                })
            })
            .unwrap();
        cx.run_until_parked();
        Self { cx, window }
    }

    /// Draws this picture, and gives how many steps it took, with the pixels.
    fn draw(&mut self, picture: Picture) -> (usize, Vec<[u8; 4]>, usize) {
        self.window
            .update(&mut *self.cx, |framed, _, cx| {
                framed.picture = picture;
                cx.notify();
            })
            .unwrap();
        self.cx.run_until_parked();
        let image = self.cx.capture_screenshot(self.window.into()).unwrap();
        let steps = self
            .window
            .update(&mut *self.cx, |framed, _, _| framed.steps);
        let width = image.size().width.0 as usize;
        (steps.unwrap(), image.pixels().to_vec(), width)
    }
}

impl Shown {
    /// The bounds of all that is not white, in units of the frame: left, top, right and bottom.
    fn drawn_at(&mut self, frame: [f32; 4], at: u64) -> Option<[f32; 4]> {
        let picture = self
            .window
            .update(&mut *self.cx, |framed, _, _| {
                framed.frame = frame;
                framed.moment.at = std::time::Duration::from_millis(at);
                framed.picture.clone()
            })
            .unwrap();
        let (_, pixels, width) = self.draw(picture);
        let scale = width as f32 / WINDOW[0];
        let unit = frame[3] / 100. * scale;
        let is_drawn = |(_, pixel): &(usize, &[u8; 4])| pixel[..3] != [255; 3];
        let places = pixels.iter().enumerate().filter(is_drawn).map(|(at, _)| {
            let [x, y] = [(at % width) as f32, (at / width) as f32];
            let [left, top] = [frame[0], frame[1]].map(|it| it * scale);
            [(x - left) / unit, (y - top) / unit]
        });
        places
            .map(|[x, y]| [x, y, x + 1. / unit, y + 1. / unit])
            .reduce(|one, other| {
                [
                    one[0].min(other[0]),
                    one[1].min(other[1]),
                    one[2].max(other[2]),
                    one[3].max(other[3]),
                ]
            })
    }

    fn show(&mut self, shapes: Value) {
        let answer = json!({"parts": [{"name": "a", "shapes": shapes}]});
        self.draw(picture(&answer).unwrap());
    }
}

#[track_caller]
fn assert_near(one: Option<[f32; 4]>, other: [f32; 4]) {
    let one = one.expect("something is drawn");
    let is_near = one
        .iter()
        .zip(&other)
        .all(|(one, other)| (one - other).abs() <= 1.);
    assert!(is_near, "{one:?} is not {other:?}");
}

#[test]
fn each_shape_is_drawn_in_its_bounds_at_every_moment_and_place() {
    let mut shown = Shown::new();
    let moves = json!({"by": [40, 20], "over": 1000});
    let other = [20., 40., 300., 200.];
    for (shape, bounds) in [
        (json!({"rect": [10, 20, 30, 40]}), [10., 20., 40., 60.]),
        (json!({"circle": [40, 30, 20]}), [20., 10., 60., 50.]),
        (
            json!({"path": [[10, 20], [40, 20], [40, 60], [10, 60]]}),
            [10., 20., 40., 60.],
        ),
        (
            json!({"image": "cat.png", "at": [10, 20, 30, 40]}),
            [10., 20., 40., 60.],
        ),
        (
            json!({"image": "cat.png", "at": [10, 20, 30, 40], "alpha": 0.5}),
            [10., 20., 40., 60.],
        ),
    ] {
        let mut shape = shape;
        shape["color"] = json!("#000000");
        shape["move"] = moves.clone();
        shown.show(json!([shape]));
        // What was made for one moment and one place is not used for another.
        assert_near(shown.drawn_at(FRAME, 0), bounds);
        let [left, top, right, bottom] = bounds;
        let moved = [left + 40., top + 20., right + 40., bottom + 20.];
        assert_near(shown.drawn_at(FRAME, 1000), moved);
        assert_near(shown.drawn_at(other, 1000), moved);
        assert_near(shown.drawn_at(other, 0), bounds);
    }
    // Something larger than its place fills it to each edge.
    shown.show(
        json!([{"path": [[-90, -90], [900, -90], [900, 900], [-90, 900]], "color": "#000000"}]),
    );
    assert_near(shown.drawn_at(FRAME, 0), [0., 0., 200., 100.]);
}

#[test]
fn a_round_corner_grows_with_its_rectangle() {
    let mut shown = Shown::new();
    let corners = json!([{
        "rect": [80, 40, 20, 20], "round": 10, "color": "#000000", "move": {"grow": 3, "over": 50},
    }]);
    shown.show(corners);
    let mut is_dark = |at: u64, x: f32, y: f32| {
        assert!(shown.drawn_at(FRAME, at).is_some());
        let image = shown.cx.capture_screenshot(shown.window.into()).unwrap();
        let width = image.size().width.0 as usize;
        let scale = width as f32 / WINDOW[0];
        let [x, y] = [(FRAME[0] + x) * scale, (FRAME[1] + y) * scale].map(|it| it as usize);
        image.pixels()[y * width + x][0] < 128
    };
    // A circle, and later one that is three times as large.
    assert!(is_dark(0, 90., 42.) && is_dark(0, 84., 44.));
    assert!(!is_dark(0, 82., 42.));
    assert!(is_dark(50, 90., 23.) && is_dark(50, 72., 32.));
    assert!(!is_dark(50, 67., 27.) && !is_dark(50, 64., 24.));
}

#[test]
fn a_text_is_in_the_middle_of_its_place_and_grows() {
    let mut shown = Shown::new();
    let text = json!([{
        "text": "ooo", "at": [100, 50], "size": 8, "color": "#000000", "move": {"grow": 2, "over": 50},
    }]);
    shown.show(text);
    let small = shown.drawn_at(FRAME, 0).unwrap();
    let large = shown.drawn_at(FRAME, 50).unwrap();
    for [left, top, right, bottom] in [small, large] {
        assert!(((left + right) / 2. - 100.).abs() < 1.5, "{left} {right}");
        let size = (bottom - top) * 2.;
        // The letters stand a little below the middle of their line.
        assert!(
            ((top + bottom) / 2. - 50.).abs() < size * 0.25,
            "{top} {bottom}"
        );
    }
    let grown = (large[2] - large[0]) / (small[2] - small[0]);
    assert!((1.8..=2.2).contains(&grown), "{grown}");
    // One letter in two sizes, of 8 and 16 units in a frame that is 100 high.
    let letters = shown.window.update(&mut *shown.cx, |framed, window, _| {
        (framed.letters.bytes, window.scale_factor())
    });
    let (bytes, scale) = letters.unwrap();
    let expected = (8. * scale).powi(2) * LETTER + (16. * scale).powi(2) * LETTER;
    assert!((bytes - expected).abs() < 1., "{bytes} is not {expected}");
}

#[test]
fn texts_come_in_four_sizes_between_one_and_twice_as_large() {
    for (size, step, is) in [
        (1., 0, 1.),
        (1.18, 0, 1.),
        (1.2, 1, 1.189),
        (2., 4, 2.),
        (6., 10, 5.657),
        (16., 16, 16.),
        (20., 17, 19.027),
        (400., 17, 19.027),
        (0.5, -4, 0.5),
    ] {
        let (number, of) = text_size(size);
        assert!(
            number == step && (of - is).abs() < 0.001,
            "{size}: {number} {of}"
        );
    }
}

/// What a script makes of this answer.
fn picture(answer: &Value) -> Option<Picture> {
    let source = Source {
        text: String::new(),
        images: vec!["cat.png".to_owned()],
        ..Source::default()
    };
    source.read(answer)
}

fn number(random: &mut fastrand::Rng) -> f64 {
    match random.u8(..6) {
        0 => random.f64() * 20_000. - 10_000.,
        _ => random.f64() * 260. - 30.,
    }
}

fn shape(random: &mut fastrand::Rng) -> Value {
    let mut place = |count: usize| (0..count).map(|_| number(random)).collect::<Vec<_>>();
    let (area, point, circle) = (place(4), place(2), place(3));
    let corners = [place(2), place(2), place(2)];
    let area = [area[0], area[1], area[2].abs(), area[3].abs()];
    let mut shape = match random.u8(..6) {
        0 => json!({"rect": area, "round": random.u8(..30)}),
        1 => json!({"circle": [circle[0], circle[1], circle[2].abs()]}),
        2 => json!({"path": corners}),
        3 => json!({"text": "ก๋วยเตี๋ยว W", "at": point, "size": random.u8(1..=20)}),
        4 => json!({"image": "cat.png", "at": area}),
        _ => json!({"group": [{"rect": area}, {"text": "MW", "at": point, "size": 20}]}),
    };
    shape["color"] = json!("#ff0000");
    shape["alpha"] = json!(random.f64());
    shape["move"] = json!({
        "by": [number(random), number(random)], "turn": number(random), "grow": random.f64() * 20.,
        "over": 1, "from": 0, "again": random.bool(),
    });
    shape
}

#[test]
fn random_pictures_never_draw_outside_of_their_place() {
    let mut shown = Shown::new();
    let mut drawn = 0;
    for seed in 0..60 {
        let mut random = fastrand::Rng::with_seed(seed);
        let shapes: Vec<_> = (0..20).map(|_| shape(&mut random)).collect();
        let answer = json!({"parts": [{"name": "a", "shapes": shapes}]});
        let picture = picture(&answer).unwrap_or_else(|| panic!("{answer}"));
        let (steps, pixels, width) = shown.draw(picture);
        drawn += steps;
        let scale = width as f32 / WINDOW[0];
        let [left, top, wide, high] = FRAME.map(|it| (it * scale) as usize);
        for (at, pixel) in pixels.iter().enumerate() {
            let (x, y) = (at % width, at / width);
            let is_inside = (left..left + wide).contains(&x) && (top..top + high).contains(&y);
            assert!(
                is_inside || pixel[..3] == [255; 3],
                "{seed}: {x} {y} {pixel:?}"
            );
        }
    }
    assert!(drawn > 300, "{drawn}");
}

#[test]
fn a_text_in_endless_sizes_ends_when_its_letters_take_too_much() {
    let mut letters = Letters::default();
    let text: String = ('a'..='z').collect();
    // 26 letters, each as high as a television in 4K.
    assert!(letters.take(&text, 0, 400.));
    let bytes = letters.bytes;
    assert!(letters.take(&text, 0, 400.), "they are known");
    assert_eq!(letters.bytes, bytes);
    let sizes = (1..1000).take_while(|size| letters.take(&text, *size, 400.));
    assert_eq!(sizes.count(), 9);
    assert!(letters.take("abc", 0, 400.), "the known ones stay");
    // Another window has other pixels.
    letters.follow((px(300.), 2.));
    assert!(letters.take(&text, 5000, 400.));
    letters.follow((px(300.), 2.));
    assert!(letters.bytes > 0.);
}

#[test]
fn a_picture_letter_is_left_out_and_the_rest_is_drawn() {
    let mut shown = Shown::new();
    let answer = |text: &str| {
        json!({"parts": [{"name": "a", "shapes": [
            {"text": text, "at": [100, 50], "size": 20, "color": "#000000"}, {"rect": [0, 0, 5, 5]},
        ]}]})
    };
    let (steps, ..) = shown.draw(picture(&answer("แมว")).unwrap());
    assert_eq!(steps, 2);
    let (steps, ..) = shown.draw(picture(&answer("แมว\u{1f431}")).unwrap());
    // A system without such a letter draws a box, which has the colour of the text.
    assert!(steps <= 2);
    let (steps, ..) = shown.draw(picture(&answer("")).unwrap());
    assert_eq!(steps, 1);
}

#[test]
fn a_text_that_has_no_room_is_not_tried_in_every_frame() {
    let mut shown = Shown::new();
    let has_room = |shown: &mut Shown, bytes: f32| {
        shown
            .window
            .update(&mut *shown.cx, |framed, _, cx| {
                framed.letters.bytes = bytes;
                cx.notify();
            })
            .unwrap();
        shown.cx.run_until_parked();
        let steps = shown
            .window
            .update(&mut *shown.cx, |framed, _, _| framed.steps);
        steps.unwrap()
    };
    shown.show(json!([{"circle": [5, 5, 1]}]));
    assert_eq!(has_room(&mut shown, MOST_IN_LETTERS), 1);
    let text = json!([{"text": "a", "at": [50, 50]}]);
    shown.show(text.clone());
    assert_eq!(has_room(&mut shown, 0.), 0);
    // The same text in another picture is a new one.
    shown.show(text);
    assert_eq!(has_room(&mut shown, 0.), 1);
}

/// GPUI takes the shape of the file for an element with an image, whatever size it is told.
#[test]
fn an_image_that_can_be_seen_through_fills_its_place_and_no_more() {
    let mut shown = Shown::new();
    for [wide, high] in [[80., 10.], [10., 80.], [40., 40.]] {
        for alpha in [1., 0.5] {
            shown.show(json!([{"image": "cat.png", "at": [10, 5, wide, high], "alpha": alpha}]));
            let expected = [10., 5., 10. + wide, 5. + high];
            assert_near(shown.drawn_at(FRAME, 0), expected);
        }
    }
}

#[test]
fn the_screen_has_the_pixels_of_the_window_and_not_its_points() {
    let screen = screen(size(px(960.), px(540.)), 2.);
    assert_eq!(screen, Screen::new(1920., 1080.));
}
