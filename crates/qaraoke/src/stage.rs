//! The screen the singer reads: the current line, filled in time, and the next one.

mod layout;
mod timing;

#[cfg(test)]
mod tests;

use std::{cell::RefCell, ops::Range, time::Duration};

use gpui::{
    App, Bounds, Context, DecorationRun, Div, Entity, Hsla, LineLayout, Pixels, Render, Rgba,
    ShapedLine, Size, Subscription, Task, TextAlign, Window, canvas, div, fill, point, prelude::*,
    px, relative, size, transparent_black,
};
use qaraoke_engine::Strengths;
use qaraoke_plugins::script::Lyrics;
use qaraoke_song::{Beat, LyricLine};

use crate::{
    background, countdown,
    picker::rows::hint,
    player::Place,
    scripts::{self, Frame, Scripts, Seen},
    theme, title_bar,
    words::{self, Text},
};
pub use layout::{Layout, text_size};
use layout::{PlacedRow, SMALLEST};
use timing::{Moment, moment};

/// Diameter of a count-in dot, for one unit of text size. The space between two is the same.
const DOT: f32 = 0.25;

/// How thick the line below a marked piece is, for one unit of text size.
const MARK: f32 = 0.06;

/// How long the title and the artist show.
const TITLE_TIME: Duration = Duration::from_secs(5);

/// How long a new value shows, for example of the key.
const VALUE_TIME: Duration = Duration::from_secs(2);

/// How long a sentence shows that nobody waited for.
const SENTENCE_TIME: Duration = Duration::from_secs(6);

/// The size of a new value, for one unit of the text around the lyrics.
const VALUE_SIZE: f32 = 1.5;

pub struct Stage {
    title: Text<String>,
    artist: Option<String>,
    /// Shows together with the title.
    singer: Option<String>,
    lyrics: Vec<LyricLine>,
    place: Box<dyn Fn(&mut App) -> Place>,
    strengths: Box<dyn Fn(&mut App) -> Strengths>,
    layout: Option<Layout>,
    /// The key for more, which shows together with the title.
    hint: Option<(&'static str, Text)>,
    /// With its size, for one unit of the text around the lyrics.
    value: Option<(Text<String>, f32)>,
    hiding_value: Option<Task<()>>,
    /// What keeps the song from going on.
    trouble: Option<Text<String>>,
    scripts: Option<WithScripts>,
}

type BeatOn = Box<dyn Fn(&mut App) -> Option<Beat>>;
type TwoLines = (usize, Layout);

/// The scripts that draw around the lyrics.
struct WithScripts {
    scripts: Entity<Scripts>,
    beat: BeatOn,
    /// The two lines that are there, in the size that a script wants: the number of the first one and their layout.
    layout: RefCell<Option<TwoLines>>,
    _news: Subscription,
}

impl Stage {
    /// `place` says where the song is, and is asked once for each frame. When the song stops moving,
    /// so do the frames, until something else draws the window.
    pub fn new(
        title: impl Into<Text<String>>,
        artist: Option<String>,
        lyrics: Vec<LyricLine>,
        place: impl Fn(&mut App) -> Place + 'static,
    ) -> Self {
        Self {
            title: title.into(),
            artist,
            singer: None,
            lyrics,
            place: Box::new(place),
            strengths: Box::new(|_| Strengths::default()),
            layout: None,
            hint: None,
            value: None,
            hiding_value: None,
            trouble: None,
            scripts: None,
        }
    }

    /// `beat` says which beat is on at the place that the lyrics show.
    pub fn with_scripts(
        mut self,
        scripts: Entity<Scripts>,
        beat: impl Fn(&mut App) -> Option<Beat> + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        self.scripts = Some(WithScripts {
            _news: cx.observe(&scripts, |_, _, cx| cx.notify()),
            scripts,
            beat: Box::new(beat),
            layout: RefCell::default(),
        });
        self
    }

    /// Says whose song it is.
    pub fn with_singer(mut self, singer: Option<String>) -> Self {
        self.singer = singer;
        self
    }

    /// `strengths` says how strong the instruments are at that place, for the picture that moves with them.
    pub fn with_strengths(mut self, strengths: impl Fn(&mut App) -> Strengths + 'static) -> Self {
        self.strengths = Box::new(strengths);
        self
    }

    pub fn with_hint(mut self, key: &'static str, does: Text) -> Self {
        self.hint = Some((key, does));
        self
    }

    /// Shows a new value for a moment, in the place of the title.
    pub fn show_value(&mut self, value: Text<String>, cx: &mut Context<Self>) {
        self.show_for(VALUE_TIME, value, VALUE_SIZE, cx);
    }

    /// The same for a whole sentence, which is smaller and stays longer.
    pub fn show_sentence(&mut self, sentence: Text<String>, cx: &mut Context<Self>) {
        self.show_for(SENTENCE_TIME, sentence, 1., cx);
    }

    fn show_for(&mut self, time: Duration, value: Text<String>, size: f32, cx: &mut Context<Self>) {
        self.value = Some((value, size));
        self.hiding_value = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(time).await;
            let _ = this.update(cx, |this, cx| {
                this.value = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Says why the song waits, in the place of the title, until this is called with `None`.
    pub fn set_trouble(&mut self, trouble: Option<Text<String>>, cx: &mut Context<Self>) {
        if self.trouble != trouble {
            self.trouble = trouble;
            cx.notify();
        }
    }
}

impl Render for Stage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let place = (self.place)(cx);
        let Place {
            position,
            is_moving,
        } = place;
        if is_moving {
            window.request_animation_frame();
        }
        let viewport = title_bar::room(window);
        let font = theme::text_font(cx);
        let layout = match self.layout.take() {
            // untested: without this, the same words are only shaped once more
            Some(layout) if layout.window == viewport && layout.font == font => layout,
            _ => {
                let texts = || self.lyrics.iter().map(LyricLine::text);
                let size = text_size(texts(), viewport, &font, window.text_system());
                Layout::new(texts(), viewport, size, font, window.text_system())
            }
        };
        self.layout = Some(layout);

        let moment = moment(&self.lyrics, position);
        let frame = self.follow_scripts(place, moment.as_ref(), viewport, window, cx);
        if frame.as_ref().is_some_and(|frame| frame.is_held) {
            window.request_animation_frame();
        }
        let scene = moment.map(|moment| self.scene(&moment, position, frame.as_ref(), window));

        let screen = self.render_screen(frame.as_ref(), viewport, cx);
        let top = self.render_top(position, viewport, cx);
        let lyrics = scene.map(|scene| scene.paint(cx));
        screen.children(top).children(lyrics)
    }
}

/// The current line and the next one, at a moment.
pub struct Scene {
    current: ShapedLine,
    rows: Vec<PlacedRow>,
    sung_bytes: usize,
    next: Option<(ShapedLine, Vec<PlacedRow>)>,
    /// The part of the current line that is underlined.
    mark: Range<usize>,
    dots: u32,
    /// Of the sung and the other part of the current line, when a script has chosen them.
    colors: Option<[Rgba; 2]>,
}

impl Scene {
    pub fn new(layout: &Layout, line: usize, sung_bytes: usize) -> Self {
        Self::placed(layout, line, sung_bytes, layout.place(line))
    }

    fn placed(
        layout: &Layout,
        line: usize,
        sung_bytes: usize,
        (rows, next): (Vec<PlacedRow>, Vec<PlacedRow>),
    ) -> Self {
        let shaped = |line: usize| layout.lines[line].shaped.clone();
        Self {
            current: shaped(line),
            rows,
            sung_bytes,
            next: (!next.is_empty()).then(|| (shaped(line + 1), next)),
            mark: 0..0,
            dots: 0,
            colors: None,
        }
    }

    pub fn with_mark(mut self, mark: Range<usize>) -> Self {
        self.mark = mark;
        self
    }

    /// Draws it from the corner of the element, which has the size that the lines were laid out for.
    pub fn paint(self, cx: &App) -> impl IntoElement + use<> {
        let muted = theme::muted(cx);
        let usual = || [theme::accent(cx), theme::text(cx)];
        let [sung, rest] = self.colors.unwrap_or_else(usual);
        let paint = move |bounds: Bounds<Pixels>, _: (), window: &mut Window, cx: &mut App| {
            let Self {
                current,
                mut rows,
                sung_bytes,
                mut next,
                mark,
                dots,
                colors: _,
            } = self;
            // Below a title bar, that is not the corner of the window.
            let next_rows = next.iter_mut().flat_map(|(_, rows)| rows);
            for row in rows.iter_mut().chain(next_rows) {
                row.origin += bounds.origin;
            }
            let top = rows[0].origin.y;
            paint_dots(dots, current.font_size, top, sung, bounds, window);
            paint_line(&current, &rows, sung_bytes, [sung, rest], window, cx);
            paint_mark(&current, &rows, &mark, window, cx);
            if let Some((next, rows)) = next {
                paint_line(&next, &rows, 0, [sung, muted], window, cx);
            }
        };
        canvas(|_, _, _| (), paint).size_full()
    }
}

impl Stage {
    /// Tells the scripts what is on, and gives what they do to the stage. `None` when there is none.
    fn follow_scripts(
        &self,
        Place {
            position,
            is_moving,
        }: Place,
        moment: Option<&Moment>,
        room: Size<Pixels>,
        window: &Window,
        cx: &mut App,
    ) -> Option<Frame> {
        let with = self.scripts.as_ref()?;
        if !with.scripts.read(cx).are_on() {
            return None;
        }
        let line = moment.map(|moment| {
            let line = &self.lyrics[moment.line];
            (moment.line, line.first_start(), line.text())
        });
        let seen = Seen {
            position,
            is_moving,
            room,
            scale: window.scale_factor(),
            line,
            beat: (with.beat)(cx),
        };
        let top = self
            .lines_at_the_top(position)
            .map(|(size, lines)| top_area(room, theme::text_size(room) * size, lines));
        let words = |lyrics: &Lyrics| {
            let line = moment.map(|moment| moment.line);
            let placed = line.map(|line| self.with_lines(line, lyrics, window, around));
            [placed, top]
        };
        let scripts = with.scripts.clone();
        scripts.update(cx, |scripts, cx| scripts.follow(&seen, words, cx))
    }

    /// The size of what is at the top now, for one unit of the text around the lyrics, and how many lines it can have.
    fn lines_at_the_top(&self, position: Duration) -> Option<(f32, f32)> {
        match (&self.trouble, &self.value) {
            // Both can be long.
            (Some(_), _) => Some((1., 2.)),
            (None, Some((_, size))) => Some((*size, if *size > 1. { 1. } else { 2. })),
            (None, None) => (position < TITLE_TIME).then(|| {
                let more = [
                    self.singer.is_some(),
                    self.artist.is_some(),
                    self.hint.is_some(),
                ];
                (1., 1. + more.into_iter().filter(|it| *it).count() as f32)
            }),
        }
    }

    /// Hands over the layout of this line and the next one as a script wants them, with their rows.
    fn with_lines<R>(
        &self,
        line: usize,
        lyrics: &Lyrics,
        window: &Window,
        read: impl FnOnce(&Layout, Rows) -> R,
    ) -> R {
        let whole = self.layout.as_ref().expect("it was made for this frame");
        let kept = self.scripts.as_ref().map(|with| with.layout.borrow_mut());
        let mut kept = kept.expect("only scripts want them in another way");
        let size = (whole.text_size * lyrics.size).max(whole.window.height * SMALLEST);
        // untested: a layout for another line or size is tested, and one that is made again without need only takes time
        let is_same = |(of, kept): &TwoLines| {
            *of == line
                && kept.text_size == size
                && kept.window == whole.window
                && kept.font == whole.font
        };
        if !kept.as_ref().is_some_and(is_same) {
            let texts = self.lyrics[line..].iter().take(2).map(LyricLine::text);
            let font = whole.font.clone();
            let layout = Layout::new(texts, whole.window, size, font, window.text_system());
            *kept = Some((line, layout));
        }
        let (_, layout) = kept.as_ref().expect("it was made just now");
        let is_usual = lyrics.y == Lyrics::default().y;
        let rows = if is_usual {
            layout.place(0)
        } else {
            let room = whole.window;
            let top = top_area(room, theme::text_size(room), MOST_LINES).bottom();
            layout.place_at(0, lyrics.y / 100., top)
        };
        read(layout, rows)
    }

    fn scene(
        &self,
        moment: &Moment,
        position: Duration,
        frame: Option<&Frame>,
        window: &Window,
    ) -> Scene {
        let sung_bytes = self.lyrics[moment.line].sung_bytes(position);
        let scene = match frame {
            None => {
                let layout = self.layout.as_ref().expect("it was made for this frame");
                Scene::new(layout, moment.line, sung_bytes)
            }
            Some(frame) => Scene {
                colors: Some([frame.sung, frame.rest]),
                ..self.with_lines(moment.line, &frame.lyrics, window, |layout, rows| {
                    Scene::placed(layout, 0, sung_bytes, rows)
                })
            },
        };
        Scene {
            dots: moment.dots,
            ..scene
        }
    }

    /// What is behind the texts: the background, and what the scripts draw.
    fn render_screen(&self, frame: Option<&Frame>, room: Size<Pixels>, cx: &mut App) -> Div {
        let Some((frame, with)) = frame.zip(self.scripts.as_ref()) else {
            return background::behind_song(&self.strengths, cx);
        };
        let screen = if frame.has_background {
            background::plain(cx)
        } else {
            background::behind_song(&self.strengths, cx)
        };
        screen.child(scripts::layers(&with.scripts, room, cx))
    }

    fn render_top(&self, position: Duration, room: Size<Pixels>, cx: &App) -> Option<Div> {
        let text_size = theme::text_size(room);
        if let Some(trouble) = &self.trouble {
            let top = at_the_top(text_size, room, cx).text_color(theme::danger(cx));
            Some(top.child(trouble.get(cx)))
        } else if let Some((value, size)) = &self.value {
            let value = div().child(value.get(cx));
            // A sentence takes a second line.
            let value = value.when(*size > 1., |value| value.truncate());
            let top = at_the_top(text_size * *size, room, cx);
            Some(top.debug_selector(|| "value".to_owned()).child(value))
        } else {
            (position < TITLE_TIME).then(|| self.render_title(room, cx))
        }
    }

    fn render_title(&self, window: Size<Pixels>, cx: &App) -> Div {
        let artist = self.artist.clone();
        let hint = self.hint.map(|(key, does)| hint(key, does.get(cx), cx));
        let singer = self.singer.as_deref().map(words::next_singer);
        at_the_top(theme::text_size(window), window, cx)
            .children(singer.map(|singer| {
                let singer = div().truncate().child(singer.get(cx));
                singer.text_color(theme::accent(cx))
            }))
            .child(div().truncate().child(self.title.get(cx)))
            .children(
                artist.map(|artist| div().truncate().text_color(theme::muted(cx)).child(artist)),
            )
            .children(hint.map(|hint| div().flex().justify_center().child(hint)))
    }

    #[cfg(test)]
    pub fn first_words(&self) -> &str {
        self.lyrics[0].text()
    }

    #[cfg(test)]
    pub fn lyrics(&self) -> &[LyricLine] {
        &self.lyrics
    }

    #[cfg(test)]
    pub fn title(&self, cx: &App) -> String {
        self.title.get(cx)
    }

    #[cfg(test)]
    pub fn singer(&self) -> Option<&str> {
        self.singer.as_deref()
    }

    #[cfg(test)]
    pub fn trouble(&self, cx: &App) -> Option<String> {
        self.trouble.as_ref().map(|trouble| trouble.get(cx))
    }

    #[cfg(test)]
    pub fn shaped_with(&self) -> Option<gpui::Font> {
        self.layout.as_ref().map(|layout| layout.font.clone())
    }

    #[cfg(test)]
    pub fn value(&self, cx: &App) -> Option<String> {
        self.value.as_ref().map(|(value, _)| value.get(cx))
    }
}

/// The most that is ever at the top: the singer, the title, the artist and the key for more.
const MOST_LINES: f32 = 4.;

/// The place of so many lines at the top, as [`at_the_top`] puts them there.
fn top_area(room: Size<Pixels>, text_size: Pixels, lines: f32) -> Bounds<Pixels> {
    let left = countdown::corner(room);
    let height = text_size * (2. + lines * theme::LINE_HEIGHT);
    Bounds::new(point(left, px(0.)), size(room.width - left * 2., height))
}

type Rows = (Vec<PlacedRow>, Vec<PlacedRow>);

/// The place that both lines take, with the dots above them.
fn around(layout: &Layout, (rows, next): Rows) -> Bounds<Pixels> {
    let both = [rows, next].into_iter().zip(&layout.lines);
    let bounds = both.flat_map(|(rows, line)| {
        let around = line.shaped.font_size / 2.;
        rows.into_iter().map(move |PlacedRow { origin, bytes }| {
            let [left, right] = [bytes.start, bytes.end].map(|at| line.shaped.x_for_index(at));
            let size = size(right - left, line.row_height());
            Bounds::new(origin + point(left, px(0.)), size).dilate(around)
        })
    });
    bounds
        .reduce(|one, other| one.union(&other))
        .unwrap_or_default()
}

/// Where no lyrics are, in the middle between two corners.
fn at_the_top(text_size: Pixels, window: Size<Pixels>, cx: &App) -> Div {
    div()
        .absolute()
        .top_0()
        .w_full()
        .py(text_size)
        .px(countdown::corner(window))
        .text_center()
        .font(theme::text_font(cx))
        .text_size(text_size)
        .line_height(relative(theme::LINE_HEIGHT))
        .text_color(theme::text(cx))
}

/// Draws a line from its one shape, with the first `sung_bytes` in the sung colour.
///
/// The colour changes between two characters and not at a place on the screen, because a mark can
/// reach over the next letter, as in รัก. An edge there would cut the mark in two.
fn paint_line(
    line: &LineLayout,
    rows: &[PlacedRow],
    sung_bytes: usize,
    [sung, not_sung]: [Rgba; 2],
    window: &mut Window,
    cx: &mut App,
) {
    let row_height = line.font_size * theme::LINE_HEIGHT;
    for PlacedRow { origin, bytes } in rows {
        let sung_end = sung_bytes.clamp(bytes.start, bytes.end);
        let colors = [
            // Each row draws the whole line and hides what is on the other rows.
            run(bytes.start, transparent_black()),
            run(sung_end - bytes.start, sung.into()),
            run(bytes.end - sung_end, not_sung.into()),
            run(line.len - bytes.end, transparent_black()),
        ];
        let painted = line.paint(
            *origin,
            row_height,
            TextAlign::Left,
            None,
            &colors,
            window,
            cx,
        );
        // A letter that the system cannot draw must not end the song.
        painted.ok();
    }
}

/// Underlines a part of a line, below the marks of its letters.
fn paint_mark(
    line: &ShapedLine,
    rows: &[PlacedRow],
    mark: &Range<usize>,
    window: &mut Window,
    cx: &App,
) {
    let thick = line.font_size * MARK;
    for PlacedRow { origin, bytes } in rows {
        let [start, end] = [mark.start, mark.end].map(|at| at.clamp(bytes.start, bytes.end));
        let left = line.x_for_index(start);
        let width = line.x_for_index(end) - left;
        let below = line.font_size * theme::LINE_HEIGHT - thick;
        let bounds = Bounds::new(*origin + point(left, below), size(width, thick));
        window.paint_quad(fill(bounds, theme::accent(cx)));
    }
}

fn run(len: usize, color: Hsla) -> DecorationRun {
    DecorationRun {
        len: len as u32,
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

/// Draws the count-in just above the line, one dot for each second left.
fn paint_dots(
    dots: u32,
    text_size: Pixels,
    line_top: Pixels,
    color: Rgba,
    area: Bounds<Pixels>,
    window: &mut Window,
) {
    let dot = text_size * DOT;
    let left = area.center().x - dot * (dots as f32 - 0.5);
    for index in 0..dots {
        let origin = point(left + dot * (2 * index) as f32, line_top - dot * 2.);
        let bounds = Bounds::new(origin, size(dot, dot));
        window.paint_quad(fill(bounds, color).corner_radii(dot / 2.));
    }
}
