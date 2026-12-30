//! Draws shapes off screen, in a part of a window.

use gpui::{Render, WindowHandle, canvas, white};
use qaraoke_plugins::script::{Moment, Source};
use serde_json::{Value, json};

use super::*;
use crate::off_screen::OffScreenApp;

/// Shows a picture inside of a frame, with nothing around it but white.
struct Framed {
    picture: Picture,
    images: Vec<Arc<RenderImage>>,
    shapes: Shapes,
    letters: Letters,
    steps: usize,
}

const WINDOW: [f32; 2] = [400., 300.];
const FRAME: [f32; 4] = [100., 80., 200., 100.];

impl Render for Framed {
    fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let [left, top, width, height] = FRAME.map(px);
        let shapes = canvas(
            move |area, window, cx| {
                this.update(cx, |this, cx| {
                    let drawn = this.picture.at(Moment::default());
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
        let images = vec![crate::background::for_display(red)];
        let [width, height] = WINDOW.map(px);
        let window = cx
            .open_headless_window(size(width, height), |_, cx| {
                cx.new(|_| Framed {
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

/// What a script makes of this answer.
fn picture(answer: &Value) -> Option<Picture> {
    let source = Source {
        text: String::new(),
        images: vec!["cat.png".to_owned()],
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
    letters.follow(2.);
    assert!(letters.take(&text, 5000, 400.));
    letters.follow(2.);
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
