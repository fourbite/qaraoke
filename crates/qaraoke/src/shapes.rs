//! Draws shapes: rectangles, circles, paths, texts and pictures. It knows nothing of who wants them.
//!
//! What takes time to make is kept for as long as the shape stays the same: a text in its size, and a path in its place.

#[cfg(test)]
mod tests;

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, Corners, DecorationRun, Font, LineLayout,
    PaintQuad, Path, PathBuilder, Pixels, Point, RenderImage, Rgba, ShapedLine, Size, TextAlign,
    TextRun, Window, div, fill, img, point, prelude::*, px, size, transparent_black,
};
use qaraoke_plugins::script::{Copies, Drawn, Form, Outline, Part, Picture, Place, Screen};

use crate::theme;

/// The largest text, for a screen that is 100 high, also after it has grown.
const LARGEST: f32 = 20.;
/// Texts come in this many sizes between one and twice as large. GPUI keeps a picture of each letter in each size.
const SIZES: f32 = 4.;
/// The bytes that those pictures may take together, for one size of the window.
const MOST_IN_LETTERS: f32 = 64. * 1024. * 1024.;
/// What a letter takes, for a square as high as its text. There are up to four pictures of it, for places between two pixels.
const LETTER: f32 = 4. * 0.4;

/// Something to draw in the paint phase.
pub enum Step {
    Quad(PaintQuad),
    Path(Path, Rgba),
    Text {
        line: Arc<ShapedLine>,
        origin: Point<Pixels>,
        color: Rgba,
        /// Letters can reach far, and nothing else would know of that.
        inside: Bounds<Pixels>,
    },
    Image(Bounds<Pixels>, Arc<RenderImage>),
    /// An image that can be seen through. Only an element can do that.
    Faded(AnyElement),
}

/// What was made for one shape.
enum Made {
    Path(Place, Option<Path>),
    /// Without a line when it cannot be drawn in this size.
    Text(Pixels, Option<Arc<ShapedLine>>),
}

/// Keeps what was made for one picture after the other.
#[derive(Default)]
pub struct Shapes {
    /// Each part is held, so that no other one can come to the same place in memory.
    parts: Vec<(Arc<Part>, HashMap<usize, Made>)>,
    area: Bounds<Pixels>,
}

/// The letters that GPUI has pictures of by now, for all shapes on a screen together.
#[derive(Default)]
pub struct Letters {
    known: HashSet<(char, i32)>,
    bytes: f32,
    /// For a screen that is this high, with so many pixels in one unit.
    screen: (Pixels, f32),
}

impl Letters {
    /// Whether there is room for this text. `step` stands for its size.
    fn take(&mut self, text: &str, step: i32, pixels: f32) -> bool {
        let new: HashSet<_> = text.chars().map(|letter| (letter, step)).collect();
        let new: Vec<_> = new.difference(&self.known).copied().collect();
        let bytes = self.bytes + new.len() as f32 * pixels * pixels * LETTER;
        // untested: no letters take exactly as much
        if bytes > MOST_IN_LETTERS {
            return false;
        }
        self.bytes = bytes;
        self.known.extend(new);
        true
    }

    fn follow(&mut self, screen: (Pixels, f32)) {
        if self.screen != screen {
            *self = Self {
                screen,
                ..Self::default()
            };
        }
    }
}

/// What is drawn, and where.
pub struct Sheet<'a> {
    pub picture: &'a Picture,
    /// The shapes of the picture at a moment.
    pub drawn: &'a [Drawn<'a>],
    pub images: &'a [Images],
    pub area: Bounds<Pixels>,
}

/// An image and its copies, from the largest to the smallest, and the same ones for the guard against flashes.
#[derive(Clone)]
pub struct Images {
    pub drawn: Vec<Arc<RenderImage>>,
    pub looked_at: Copies,
}

/// The screen as it has to be for the guard and for the drawing.
pub fn screen(room: Size<Pixels>, scale: f32) -> Screen {
    let [width, height] = [room.width, room.height].map(|it| f32::from(it) * scale);
    Screen::new(width, height)
}

impl Shapes {
    /// Makes everything ready. This is for the prepaint phase.
    pub fn prepare(
        &mut self,
        sheet: &Sheet,
        letters: &mut Letters,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<Step> {
        let mut area = sheet.area;
        // Every shape is on whole pixels of the area.
        area.origin = window.pixel_snap_point(area.origin);
        let mut before = std::mem::take(&mut self.parts);
        if self.area != area {
            before.clear();
        }
        let parts = sheet.picture.parts.iter().map(|part| {
            let same = before
                .iter()
                .position(|(other, _)| Arc::ptr_eq(part, other));
            same.map_or_else(
                || (part.clone(), HashMap::new()),
                |at| before.swap_remove(at),
            )
        });
        self.parts = parts.collect();
        self.area = area;
        letters.follow((area.size.height, window.scale_factor()));
        let mut making = Making {
            area,
            unit: area.size.height / 100.,
            screen: screen(area.size, window.scale_factor()),
            images: sheet.images,
            letters,
        };
        sheet
            .drawn
            .iter()
            .filter_map(|shape| {
                let made = &mut self.parts[shape.part].1;
                making.step(shape, made, window, cx)
            })
            .collect()
    }
}

/// Draws all of it, and nothing outside of `area`.
pub fn paint(steps: Vec<Step>, area: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    let mask = ContentMask { bounds: area };
    window.with_content_mask(Some(mask), |window| {
        for step in steps {
            step.paint(window, cx);
        }
    });
}

impl Step {
    fn paint(self, window: &mut Window, cx: &mut App) {
        match self {
            Self::Quad(quad) => window.paint_quad(quad),
            Self::Path(path, color) => window.paint_path(path, color),
            Self::Text {
                line,
                origin,
                color,
                inside,
            } => {
                let run = DecorationRun {
                    len: line.text.len() as u32,
                    color: color.into(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let row = line.font_size * theme::LINE_HEIGHT;
                let left = TextAlign::Left;
                let mask = ContentMask { bounds: inside };
                window.with_content_mask(Some(mask), |window| {
                    // A letter that the system cannot draw must not end the song.
                    let _ = LineLayout::paint(&line, origin, row, left, None, &[run], window, cx);
                });
            }
            Self::Image(bounds, image) => {
                let _ = window.paint_image(bounds, bounds, Corners::default(), image, 0, false);
            }
            Self::Faded(mut element) => element.paint(window, cx),
        }
    }
}

struct Making<'a> {
    area: Bounds<Pixels>,
    /// A hundredth of the height.
    unit: Pixels,
    screen: Screen,
    images: &'a [Images],
    letters: &'a mut Letters,
}

impl Making<'_> {
    fn point(&self, [x, y]: [f32; 2]) -> Point<Pixels> {
        self.area.origin + point(self.unit * x, self.unit * y)
    }

    fn bounds(&self, [left, top, right, bottom]: [f32; 4]) -> Bounds<Pixels> {
        Bounds::from_corners(self.point([left, top]), self.point([right, bottom]))
    }

    fn step(
        &mut self,
        shape: &Drawn,
        made: &mut HashMap<usize, Made>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Step> {
        let [r, g, b] = shape.color;
        let color = Rgba {
            r,
            g,
            b,
            a: shape.alpha,
        };
        match (shape.outline(&self.screen)?, shape.form) {
            (Outline::Path(points), _) => {
                let known = made.remove(&shape.number);
                let path = match known {
                    // untested: a path at another place is tested, and one that is made again without need only takes time
                    Some(Made::Path(place, path)) if place == shape.place => path,
                    _ => self.path(points),
                };
                made.insert(shape.number, Made::Path(shape.place, path.clone()));
                path.map(|path| Step::Path(path, color))
            }
            (Outline::Rect { area, .. }, Form::Text { at, size, text }) => {
                let known = made.remove(&shape.number);
                let (size, line) = self.text(text, size * shape.place.scale, known, window, cx);
                made.insert(shape.number, Made::Text(size, line.clone()));
                // A part of its place can be outside of the screen, so that has another middle.
                let middle = self.point(shape.place.of(*at));
                line.map(|line| self.written(line, middle, self.bounds(area), color))
            }
            (Outline::Rect { area, .. }, Form::Image { number, .. }) => {
                let images = self.images.get(*number)?;
                let fitting = images.looked_at.fitting(area, &self.screen);
                let image = images.drawn.get(fitting)?.clone();
                self.image(self.bounds(area), image, shape.alpha, window, cx)
            }
            (Outline::Rect { area, round }, _) => Some(self.quad(area, round, color)),
        }
    }

    /// A text around `middle`, and nothing of it outside of its box.
    fn written(
        &self,
        line: Arc<ShapedLine>,
        middle: Point<Pixels>,
        inside: Bounds<Pixels>,
        color: Rgba,
    ) -> Step {
        let half = point(line.width(), line.font_size * theme::LINE_HEIGHT) / 2.;
        Step::Text {
            line,
            origin: middle - half,
            color,
            inside,
        }
    }

    fn quad(&self, area: [f32; 4], round: f32, color: Rgba) -> Step {
        Step::Quad(fill(self.bounds(area), color).corner_radii(self.unit * round))
    }

    fn path(&self, points: Vec<[f32; 2]>) -> Option<Path> {
        let points: Vec<_> = points.into_iter().map(|at| self.point(at)).collect();
        let mut path = PathBuilder::fill();
        path.add_polygon(&points, true);
        path.build().ok()
    }

    /// The text in the next smaller size of those that there are, unless that is known.
    fn text(
        &mut self,
        text: &str,
        size: f32,
        known: Option<Made>,
        window: &Window,
        cx: &App,
    ) -> (Pixels, Option<Arc<ShapedLine>>) {
        let (step, size) = step_of(size);
        let size = self.unit * size;
        // untested: a text in another size is tested, and one that is made again without need only takes time
        if let Some(Made::Text(of, line)) = known
            && of == size
        {
            return (size, line);
        }
        let pixels = f32::from(size) * window.scale_factor();
        let has_room = !text.is_empty() && self.letters.take(text, step, pixels);
        if !has_room {
            return (size, None);
        }
        let line = shape_text(text, size, theme::text_font(cx), window);
        // A picture letter has colours of its own, whatever the script says, and could flash.
        let mut glyphs = line.runs.iter().flat_map(|run| run.glyphs.iter());
        let has_picture = glyphs.any(|glyph| glyph.is_emoji);
        (size, (!has_picture).then(|| Arc::new(line)))
    }

    fn image(
        &self,
        bounds: Bounds<Pixels>,
        image: Arc<RenderImage>,
        alpha: f32,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Step> {
        if alpha >= 1. {
            return Some(Step::Image(bounds, image));
        }
        // Otherwise the element takes the shape of the file, and is far too high in a flat place.
        let shape = bounds.size.width / bounds.size.height.max(px(0.01));
        let image = img(image)
            .size_full()
            .aspect_ratio(shape)
            .object_fit(gpui::ObjectFit::Fill);
        let mut element = div()
            .w(bounds.size.width)
            .h(bounds.size.height)
            .opacity(alpha)
            .child(image)
            .into_any_element();
        let room = size(bounds.size.width, bounds.size.height).map(AvailableSpace::Definite);
        element.prepaint_as_root(bounds.origin, room, window, cx);
        Some(Step::Faded(element))
    }
}

/// The next smaller one of the sizes that there are, with its number.
fn step_of(size: f32) -> (i32, f32) {
    let step = (size.min(LARGEST).log2() * SIZES).floor();
    (step as i32, (step / SIZES).exp2())
}

fn shape_text(text: &str, size: Pixels, font: Font, window: &Window) -> ShapedLine {
    let run = TextRun {
        len: text.len(),
        font,
        color: transparent_black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let text = text.to_owned().into();
    // Never zero, which some systems read as their own usual size.
    let size = size.max(px(1.));
    window.text_system().shape_line(text, size, &[run], None)
}
