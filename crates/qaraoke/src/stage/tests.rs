//! Draws the stage off screen, with a clock that the test sets, and reads the picture.

use std::{cell::Cell, rc::Rc};

use gpui::{Size, TestAppContext, TextRenderingMode, VisualTestContext, WindowHandle, font};

use super::*;

/// Words with marks above and below, and how many separate shapes are above the letters, are
/// letters, and are below them.
const WORDS: [(&str, [usize; 3]); 6] = [
    ("ที่", [2, 1, 0]),
    ("น้ำ", [2, 2, 0]),
    ("ผู้", [1, 1, 1]),
    ("ปิ่น", [2, 2, 0]),
    ("เก็บ", [1, 3, 0]),
    ("ก๋วยเตี๋ยว", [3, 7, 0]),
];

const WINDOWS: [(f32, f32); 4] = [(960., 600.), (1280., 800.), (1920., 1080.), (3840., 2160.)];

fn secs(secs: u64) -> Duration {
    Duration::from_secs(secs)
}

/// A line whose characters are sung one second apart, the first at `start`.
fn line(start: u64, text: &str) -> LyricLine {
    let whole = LyricLine::new([(Duration::ZERO, text)]).unwrap();
    let characters = whole.characters().iter().zip(start..);
    LyricLine::new(characters.map(|(c, at)| (secs(at), &text[c.bytes.clone()]))).unwrap()
}

struct Screen {
    cx: TestAppContext,
    window: WindowHandle<Stage>,
    time: Rc<Cell<Duration>>,
}

impl Screen {
    fn new((width, height): (f32, f32), lyrics: Vec<LyricLine>) -> Self {
        let cx = TestAppContext::builder()
            .with_text_system(gpui_platform::current_text_system())
            .with_renderer_factory(gpui_platform::current_headless_renderer)
            .build();
        cx.update(|cx| {
            theme::load_font(cx);
            // Coloured edges on letters would look like the wrong colour to these tests.
            cx.set_text_rendering_mode(TextRenderingMode::Grayscale);
        });
        let time = Rc::new(Cell::new(Duration::ZERO));
        let clock = time.clone();
        let window = cx
            .open_headless_window(size(px(width), px(height)), |_, cx| {
                cx.new(|_| Stage::new(lyrics, move || clock.get()))
            })
            .unwrap();
        cx.run_until_parked();
        Self { cx, window, time }
    }

    fn picture_at(&mut self, time: Duration) -> Picture {
        self.time.set(time);
        self.window
            .update(&mut self.cx, |_, _, cx| cx.notify())
            .unwrap();
        self.cx.run_until_parked();
        self.picture()
    }

    fn picture(&mut self) -> Picture {
        let image = self.cx.capture_screenshot(self.window.into()).unwrap();
        Picture {
            width: image.size().width.0 as usize,
            pixels: image.pixels().to_vec(),
        }
    }

    fn with_layout<R>(&mut self, read: impl FnOnce(&Layout) -> R) -> R {
        self.window
            .update(&mut self.cx, |stage, _, _| {
                read(stage.layout.as_ref().unwrap())
            })
            .unwrap()
    }
}

struct Picture {
    width: usize,
    /// Blue, green, red, alpha.
    pixels: Vec<[u8; 4]>,
}

/// A group of drawn pixels that touch each other.
struct Shape {
    top: usize,
    bottom: usize,
    left: usize,
    sung: usize,
    not_sung: usize,
}

impl Picture {
    /// The shapes in the picture from left to right. Only the sung colour has more green than blue.
    fn shapes(&self) -> Vec<Shape> {
        let height = self.pixels.len() / self.width;
        let mut left_to_find: Vec<bool> = self.pixels.iter().map(|p| p[1] > 0x58).collect();
        let mut shapes = Vec::new();
        for first in 0..self.pixels.len() {
            if !std::mem::take(&mut left_to_find[first]) {
                continue;
            }
            let (x, y) = (first % self.width, first / self.width);
            let mut shape = Shape {
                top: y,
                bottom: y,
                left: x,
                sung: 0,
                not_sung: 0,
            };
            let mut open = vec![(x, y)];
            while let Some((x, y)) = open.pop() {
                shape.top = shape.top.min(y);
                shape.bottom = shape.bottom.max(y);
                shape.left = shape.left.min(x);
                let [blue, green, ..] = self.pixels[y * self.width + x];
                if green > blue {
                    shape.sung += 1;
                } else {
                    shape.not_sung += 1;
                }
                for y in y.saturating_sub(1)..=(y + 1).min(height - 1) {
                    for x in x.saturating_sub(1)..=(x + 1).min(self.width - 1) {
                        if std::mem::take(&mut left_to_find[y * self.width + x]) {
                            open.push((x, y));
                        }
                    }
                }
            }
            shapes.push(shape);
        }
        shapes.sort_by_key(|shape| shape.left);
        shapes
    }

    fn has(&self, color: Rgba) -> bool {
        let [r, g, b] = [color.r, color.g, color.b].map(|part| (part * 255.).round() as u8);
        self.pixels.iter().any(|pixel| pixel[..3] == [b, g, r])
    }

    /// Rows of the picture with something in this colour or close to it, as part of the height.
    fn rows_with(&self, close: impl Fn([u8; 4]) -> bool) -> Option<(f32, f32)> {
        let height = self.pixels.len() / self.width;
        let mut rows = (0..height).filter(|y| {
            self.pixels[y * self.width..][..self.width]
                .iter()
                .any(|p| close(*p))
        });
        let first = rows.next()?;
        let last = rows.next_back().unwrap_or(first);
        Some((first as f32 / height as f32, last as f32 / height as f32))
    }
}

#[test]
fn text_uses_the_bundled_font() {
    let mut screen = Screen::new(WINDOWS[0], vec![line(1, "ก๋วยเตี๋ยว ABC 123")]);
    let fonts = screen.with_layout(|layout| {
        let runs = &layout.lines[0].shaped.runs;
        runs.iter().map(|run| run.font_id).collect::<Vec<_>>()
    });
    assert!(!fonts.is_empty());
    for id in fonts {
        // A font used in place of a missing one has no name here.
        let used = screen.cx.update(|cx| cx.text_system().get_font_for_id(id));
        assert_eq!(used, Some(font(theme::FONT)));
    }
}

#[test]
fn thai_marks_sit_apart_above_and_below_their_letters() {
    for (word, expected) in WORDS {
        let mut screen = Screen::new(WINDOWS[0], vec![line(10, word)]);
        let picture = screen.picture_at(Duration::ZERO);
        let scale = picture.width as f32 / WINDOWS[0].0;
        let baseline = screen.with_layout(|layout| {
            let line = &layout.lines[0];
            let space = line.row_height() - line.shaped.ascent - line.shaped.descent;
            layout.place(0, 0).0[0].origin.y + space / 2. + line.shaped.ascent
        });
        let baseline = f32::from(baseline) * scale;
        let size = f32::from(screen.with_layout(|layout| layout.lines[0].shaped.font_size)) * scale;
        // Every letter passes this height, and no mark does.
        let letters = baseline - size * 0.25;

        let mut found = [0; 3];
        for shape in picture.shapes() {
            if (shape.bottom as f32) < letters {
                found[0] += 1;
            } else if shape.top as f32 > baseline {
                found[2] += 1;
            } else {
                assert!(
                    shape.top as f32 <= letters,
                    "{word}: a mark is on the letters"
                );
                found[1] += 1;
            }
        }
        assert_eq!(found, expected, "{word}: above, letters, below");
    }
}

/// A mark that reaches past the edge of its character would show in two colours here.
#[test]
fn a_letter_and_its_marks_fill_together() {
    for (word, shapes) in WORDS {
        let lyrics = line(1, word);
        let mut screen = Screen::new(WINDOWS[0], vec![lyrics.clone()]);
        // How many shapes each character is made of. The font draws ำ as two.
        let parts = lyrics.characters().iter().map(|character| {
            let text = &lyrics.text()[character.bytes.clone()];
            text.chars().count() + text.matches('ำ').count()
        });
        let mut expected = 0;
        for (time, parts) in (1..).zip(parts) {
            expected += parts;
            let picture = screen.picture_at(secs(time));
            let found = picture.shapes();
            assert_eq!(found.len(), shapes.iter().sum::<usize>());
            for shape in &found {
                assert!(
                    shape.sung == 0 || shape.not_sung == 0,
                    "{word} at {time}: split"
                );
            }
            let sung = found.iter().filter(|shape| shape.sung > 0).count();
            assert_eq!(sung, expected, "{word} at {time}");
        }
    }
}

#[test]
fn sung_letters_have_no_pale_rim() {
    let mut screen = Screen::new(WINDOWS[0], vec![line(0, "ที่นี่")]);
    let picture = screen.picture_at(secs(9));
    assert!(picture.has(theme::accent()));
    assert!(
        picture
            .pixels
            .iter()
            .all(|[blue, green, ..]| *green < 0x30 || green > blue)
    );
}

#[test]
fn the_line_is_in_the_middle_and_the_next_below_it() {
    for window in WINDOWS {
        let mut screen = Screen::new(window, vec![line(1, "ร้องเพลงกัน"), line(90, "คืนนี้")]);
        let picture = screen.picture_at(secs(50));
        assert!(picture.has(theme::accent()) && picture.has(theme::muted()));
        assert!(!picture.has(theme::text()));

        let sung = picture.rows_with(|[b, g, ..]| g > 0x58 && g > b).unwrap();
        let next = picture.rows_with(|[b, g, ..]| g > 0x58 && b >= g).unwrap();
        assert!(sung.0 < 0.5 && 0.5 < sung.1, "{window:?}: {sung:?}");
        assert!(
            sung.1 < next.0 && next.1 < 0.95,
            "{window:?}: {sung:?} {next:?}"
        );
    }
}

#[test]
fn text_size_follows_the_longest_line_and_the_window() {
    // Words the length of a usual line, then one too long for any window.
    let short = "คืนนี้";
    let usual = "ร้องเพลงด้วยกันทั้งคืนจนฟ้าสางแล้วนอน";
    let long = "ร้องเพลงด้วยกัน ทั้งคืนจนฟ้าสาง ".repeat(4);
    for window in WINDOWS {
        let mut sizes = Vec::new();
        for longest in [short, usual, &long] {
            let mut screen = Screen::new(window, vec![line(1, short), line(90, longest)]);
            screen.with_layout(|layout| {
                let size = layout.lines[0].shaped.font_size;
                assert_eq!(size, layout.lines[1].shaped.font_size);
                sizes.push(f32::from(size) / window.1);
                for index in [0, 1] {
                    for row in layout.place(index, 0).0 {
                        assert!(row.left >= px(0.) && row.right <= px(window.0));
                        let off_centre = row.left + row.right - px(window.0);
                        assert!(off_centre.abs() < px(0.5));
                    }
                }
                assert_eq!(layout.lines[1].rows.len() > 1, longest == long);
            });
        }
        assert!((sizes[0] - 0.12).abs() < 1e-4, "{window:?}: {sizes:?}");
        assert!(sizes[1] < 0.12 && sizes[1] > 0.06, "{window:?}: {sizes:?}");
        assert!((sizes[2] - 0.06).abs() < 1e-4, "{window:?}: {sizes:?}");
    }
}

/// In thousandths, so that rounding does not show.
fn filled_part(row: &PlacedRow) -> i32 {
    ((row.sung - row.left) / (row.right - row.left) * 1000.).round() as i32
}

#[test]
fn a_long_line_breaks_at_spaces_and_fills_row_by_row() {
    let text = "ร้องเพลงด้วยกัน ทั้งคืนจนฟ้าสาง ".repeat(3);
    let lyrics = line(1, &text);
    let mut screen = Screen::new(WINDOWS[0], vec![lyrics.clone()]);
    screen.with_layout(|layout| {
        let rows = &layout.lines[0].rows;
        assert!(rows.len() > 1);
        let words: Vec<_> = rows
            .iter()
            .flat_map(|row| lyrics.text()[row.clone()].split(' '))
            .collect();
        assert_eq!(words, lyrics.text().split(' ').collect::<Vec<_>>());

        let filled = |sung_bytes| {
            let placed = layout.place(0, sung_bytes).0;
            [&placed[0], &placed[1]].map(|row| filled_part(row))
        };
        assert_eq!(filled(0), [0, 0]);
        let [first, second] = filled(rows[0].end - 3);
        assert!(first > 800 && first < 1000 && second == 0);
        assert_eq!(filled(rows[0].end), [1000, 0]);
        let mut characters = lyrics.characters().iter();
        let on_second_row = characters.find(|c| c.bytes.start == rows[1].start).unwrap();
        let [first, second] = filled(on_second_row.bytes.end);
        assert!(first == 1000 && second > 0 && second < 200);
    });

    // The two rows are one below the other, and both are drawn.
    let sung = secs(1 + text.chars().count() as u64);
    let (top, bottom) = screen
        .picture_at(sung)
        .rows_with(|[b, g, ..]| g > 0x58 && g > b)
        .unwrap();
    assert!(bottom - top > 0.06 * 1.5);
    assert!((top + bottom - 1.).abs() < 0.06);
}

#[test]
fn only_a_line_that_cannot_break_gets_smaller_than_the_rest() {
    let endless = "ร้องเพลงด้วยกันทั้งคืนจนฟ้าสาง".repeat(4);
    let mut screen = Screen::new(WINDOWS[0], vec![line(1, "คืนนี้"), line(9, &endless)]);
    screen.with_layout(|layout| {
        let sizes = [0, 1].map(|line| f32::from(layout.lines[line].shaped.font_size));
        assert!((sizes[0] - 36.).abs() < 0.01 && sizes[1] < 36., "{sizes:?}");
        let row = &layout.place(1, 0).0[0];
        assert!(row.left >= px(0.) && row.right <= px(960.));
    });
}

#[test]
fn dots_above_the_line_count_the_singer_in() {
    let mut screen = Screen::new(WINDOWS[0], vec![line(10, "กกก")]);
    let mut dots_at = |time| {
        let shapes = screen.picture_at(secs(time)).shapes();
        let dots: Vec<_> = shapes.iter().filter(|shape| shape.sung > 0).collect();
        let letters_top = shapes
            .iter()
            .filter(|s| s.not_sung > 0)
            .map(|s| s.top)
            .min();
        assert!(dots.iter().all(|dot| Some(dot.bottom) < letters_top));
        dots.len()
    };
    assert_eq!([6, 7, 8, 9].map(&mut dots_at), [0, 3, 2, 1]);
}

#[test]
fn the_stage_follows_its_clock_forward_and_back() {
    let mut screen = Screen::new(WINDOWS[0], vec![line(1, "ที่นี่"), line(9, "คืนนี้")]);
    // Nothing but the clock changes here: the stage asks for each next frame.
    let mut sung_at = |time| {
        screen.time.set(secs(time));
        screen.picture();
        let shapes = screen.picture().shapes();
        shapes.iter().filter(|shape| shape.sung > 0).count()
    };
    assert_eq!([1, 2, 1, 0].map(&mut sung_at), [3, 6, 3, 1]);
}

#[test]
fn a_new_window_size_gives_a_new_text_size() {
    let mut screen = Screen::new(WINDOWS[0], vec![line(1, "คืนนี้")]);
    let new: Size<Pixels> = size(px(1920.), px(1080.));
    VisualTestContext::from_window(screen.window.into(), &screen.cx).simulate_resize(new);
    screen.picture_at(secs(1));
    let text_size = screen.with_layout(|layout| layout.lines[0].shaped.font_size);
    assert!((text_size - px(1080. * 0.12)).abs() < px(0.01));
}

#[test]
fn a_song_without_words_shows_an_empty_stage() {
    let mut screen = Screen::new(WINDOWS[0], Vec::new());
    let picture = screen.picture_at(secs(5));
    assert!(
        picture
            .pixels
            .iter()
            .all(|pixel| pixel[..3] == [0x12, 0x0B, 0x0B])
    );
}
