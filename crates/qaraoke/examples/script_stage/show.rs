//! The lyrics with what the scripts draw around them. This stands in for the stage of the app.

use std::{sync::Arc, time::Duration};

use gpui::{
    App, Bounds, Context, Corners, DecorationRun, Pixels, Point, Render, RenderImage, Rgba,
    ShapedLine, TextAlign, TextRun, Window, canvas, div, fill, font, point, prelude::*, px, size,
    transparent_black,
};
use qaraoke::theme::{self, Theme};
use qaraoke_song::LyricLine;

use super::{
    flash::{self, Guard, Layer},
    picture::{Drawn, Form, Lyrics, Picture},
    script::Script,
};

/// The usual size of the lyrics, as a part of the height.
const TEXT: f32 = 0.12;
const LEAD: Duration = Duration::from_secs(1);

/// The pictures of a package, ready to be drawn, with the mean colour of each.
#[derive(Clone, Default)]
pub struct Images {
    drawn: Vec<Arc<RenderImage>>,
    means: Vec<[f32; 4]>,
}

impl Images {
    pub fn read(files: &[&[u8]]) -> Self {
        let mut images = Self::default();
        for file in files {
            let mut picture = image::load_from_memory(file)
                .expect("the picture is ours")
                .into_rgba8();
            let count = (picture.width() * picture.height()) as f32 * 255.;
            let sums = picture.pixels().fold([0.; 4], |sums, pixel| {
                std::array::from_fn(|at| sums[at] + f32::from(pixel.0[at]))
            });
            images.means.push(sums.map(|sum| sum / count));
            // GPUI has blue first.
            picture.pixels_mut().for_each(|pixel| pixel.0.swap(0, 2));
            let (width, height) = picture.dimensions();
            let frame =
                gpui::ImageFrame::from_bgra(width, height, picture.into_raw(), Duration::ZERO);
            let frame = frame.expect("the picture has its size");
            images
                .drawn
                .push(Arc::new(RenderImage::from_frames([frame])));
        }
        images
    }
}

/// What was drawn: the pictures, and the place in the song that says how far their shapes have moved.
#[derive(Clone, Default)]
struct Shown {
    pictures: Vec<Option<Arc<Picture>>>,
    at: Duration,
}

pub struct Show {
    lyrics: Vec<LyricLine>,
    scripts: Vec<(Script, Images)>,
    /// The place in the song. It comes from the sound in the app.
    pub position: Duration,
    /// The same as `position`, unless the song stands still or jumps.
    pub now: Duration,
    shown: Shown,
    guard: Guard,
    /// How much darker it is behind the words. It only goes up, because a change would be seen.
    shade: f32,
    line: Option<(usize, Pixels, ShapedLine)>,
    pub held_frames: usize,
}

impl Show {
    pub fn new(lyrics: Vec<LyricLine>, scripts: Vec<(Script, Images)>) -> Self {
        Self {
            lyrics,
            scripts,
            position: Duration::ZERO,
            now: Duration::ZERO,
            shown: Shown::default(),
            guard: Guard::new(),
            shade: 0.,
            line: None,
            held_frames: 0,
        }
    }

    pub fn scripts(&self) -> impl Iterator<Item = &Script> {
        self.scripts.iter().map(|(script, _)| script)
    }

    pub fn tell(&self, event: &serde_json::Value) {
        self.scripts().for_each(|script| script.tell(event.clone()));
    }

    fn layers<'a>(scripts: &'a [(Script, Images)], shown: &'a Shown) -> Vec<Layer<'a>> {
        let pictures = shown.pictures.iter().zip(scripts);
        pictures
            .filter_map(|(picture, (_, images))| {
                Some(Layer {
                    shapes: picture.as_ref()?.at(shown.at),
                    images: &images.means,
                })
            })
            .collect()
    }

    /// The pictures of this moment, or the ones before when these would flash. Also the lyrics of the lowest script, which
    /// is the one that has the stage.
    fn look(&mut self, width: f32, background: Rgba) -> Lyrics {
        let wanted = Shown {
            pictures: self.scripts().map(Script::picture).collect(),
            at: self.position,
        };
        let light = flash::light(background, &Self::layers(&self.scripts, &wanted), width);
        if self.guard.allows(&light, self.now) {
            self.shown = wanted;
            let lyrics = self.lyrics_of_stage();
            let height = TEXT * 100. * lyrics.size * theme::LINE_HEIGHT;
            let (top, bottom) = (lyrics.y - height / 2., lyrics.y + height * 1.5);
            let bright = flash::brightest(&light, top, bottom);
            while bright * (1. - self.shade).powi(2) > theme::brightest_behind_text() {
                self.shade += 0.05;
            }
        } else {
            self.held_frames += 1;
        }
        self.lyrics_of_stage()
    }

    fn lyrics_of_stage(&self) -> Lyrics {
        let stage = self.shown.pictures.iter().flatten().next();
        stage.map_or_else(Lyrics::default, |picture| picture.lyrics)
    }

    fn shape(&self, line: usize, text_size: Pixels, window: &Window) -> ShapedLine {
        shape(self.lyrics[line].text(), text_size, window)
    }
}

impl Render for Show {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let unit = viewport.height / 100.;
        let background = theme::background(cx);
        let width = viewport.width / unit;
        let placed = self.look(width, background);

        let line = self
            .lyrics
            .partition_point(|line| line.first_start() <= self.position + LEAD)
            .saturating_sub(1);
        let text_size = viewport.height * TEXT * placed.size;
        if self.line.as_ref().map(|(line, size, _)| (*line, *size)) != Some((line, text_size)) {
            self.line = Some((line, text_size, self.shape(line, text_size, window)));
        }
        let (_, _, current) = self.line.clone().expect("it was shaped just now");
        let sung = self.lyrics[line].sung_bytes(self.position);
        let next =
            (line + 1 < self.lyrics.len()).then(|| self.shape(line + 1, text_size * 0.7, window));

        let colors = Theme::current(cx).colors();
        let color = |wanted: Option<[f32; 3]>, usual| readable(wanted).unwrap_or(usual);
        let (sung_color, rest) = (
            color(placed.sung, colors.accent),
            color(placed.rest, colors.text),
        );
        let (shade, shown) = (self.shade, self.shown.clone());
        let images: Vec<_> = self
            .scripts
            .iter()
            .map(|(_, images)| images.clone())
            .collect();
        let view = canvas(
            |_, _, _| (),
            move |_, _, window, cx| {
                for (picture, images) in shown.pictures.iter().zip(&images) {
                    let Some(picture) = picture else { continue };
                    for shape in picture.at(shown.at) {
                        paint(&shape, images, unit, window, cx);
                    }
                }
                let row = text_size * theme::LINE_HEIGHT;
                let top = unit * placed.y - row / 2.;
                if shade > 0. {
                    let band = Bounds::new(
                        point(viewport.width * ((1. - flash::WORDS) / 2.), top),
                        size(viewport.width * flash::WORDS, row * 2.),
                    );
                    window.paint_quad(fill(
                        band,
                        Rgba {
                            a: shade,
                            ..background
                        },
                    ));
                }
                let runs = [run(sung, sung_color), run(current.text.len() - sung, rest)];
                paint_line(&current, top, row, viewport.width, &runs, window, cx);
                if let Some(next) = next {
                    let runs = [run(next.text.len(), colors.muted)];
                    let row_of_next = row * 0.7;
                    paint_line(
                        &next,
                        top + row,
                        row_of_next,
                        viewport.width,
                        &runs,
                        window,
                        cx,
                    );
                }
            },
        );
        div().size_full().bg(background).child(view.size_full())
    }
}

/// The colour that a script wants for the words, when it can be read on everything that the app lets be behind them.
fn readable(rgb: Option<[f32; 3]>) -> Option<Rgba> {
    let [r, g, b] = rgb?;
    let light = theme::luminance([r, g, b].map(theme::linear));
    let is_readable = (light + 0.05) / (theme::brightest_behind_text() + 0.05) >= 4.5;
    is_readable.then_some(Rgba { r, g, b, a: 1. })
}

fn shape(text: &str, text_size: Pixels, window: &Window) -> ShapedLine {
    let run = TextRun {
        len: text.len(),
        font: font(theme::FONT),
        color: transparent_black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let text = text.to_owned().into();
    window
        .text_system()
        .shape_line(text, text_size, &[run], None)
}

fn run(length: usize, color: Rgba) -> DecorationRun {
    DecorationRun {
        len: length as u32,
        color: color.into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

/// In the middle of the width.
fn paint_line(
    line: &ShapedLine,
    top: Pixels,
    row: Pixels,
    width: Pixels,
    runs: &[DecorationRun],
    window: &mut Window,
    cx: &mut App,
) {
    let origin = point((width - line.width()) / 2., top);
    // A letter that the system cannot draw must not end the song.
    let _ = gpui::LineLayout::paint(line, origin, row, TextAlign::Left, None, runs, window, cx);
}

fn paint(shape: &Drawn, images: &Images, unit: Pixels, window: &mut Window, cx: &mut App) {
    let [r, g, b] = shape.color.rgb;
    let color = Rgba {
        r,
        g,
        b,
        a: shape.color.alpha,
    };
    if color.a <= 0. {
        return;
    }
    let at = |[x, y]: [f32; 2]| -> Point<Pixels> {
        point(unit * (x + shape.by[0]), unit * (y + shape.by[1]))
    };
    let area = |[x, y, width, height]: [f32; 4]| {
        Bounds::new(
            at([x, y]),
            size(unit * width.max(0.), unit * height.max(0.)),
        )
    };
    match shape.form {
        Form::Rect { at, round } => {
            window.paint_quad(fill(area(*at), color).corner_radii(unit * *round));
        }
        Form::Circle { at: [x, y], radius } => {
            let radius = radius.max(0.);
            let bounds = area([x - radius, y - radius, radius * 2., radius * 2.]);
            window.paint_quad(fill(bounds, color).corner_radii(unit * radius));
        }
        Form::Path(points) => {
            let mut path = gpui::PathBuilder::fill();
            let points: Vec<_> = points.iter().copied().map(at).collect();
            path.add_polygon(&points, true);
            // Points on one line have nothing to fill.
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        }
        Form::Text {
            at: middle,
            size,
            text,
        } => {
            let line = self::shape(text, unit * *size, window);
            let row = unit * *size * theme::LINE_HEIGHT;
            let [x, y] = *middle;
            let origin = at([x, y]) - point(line.width() / 2., row / 2.);
            let runs = [run(text.len(), color)];
            let _ = gpui::LineLayout::paint(
                &line,
                origin,
                row,
                TextAlign::Left,
                None,
                &runs,
                window,
                cx,
            );
        }
        Form::Image { at, number } => {
            let bounds = area(*at);
            let image = images.drawn[*number].clone();
            let _ = window.paint_image(bounds, bounds, Corners::default(), image, 0, false);
        }
        Form::Group(_) => {}
    }
}
