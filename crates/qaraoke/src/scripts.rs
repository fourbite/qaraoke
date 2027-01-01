//! The scripts that are on: what they hear, and what is seen of them. docs/architecture.md, Scripts, says how that goes.
//!
//! The stage asks once for each frame. Nothing here waits for a script.

use std::{
    hash::{BuildHasher, RandomState},
    sync::Arc,
    time::{Duration, Instant},
};

use async_channel::Sender;
use gpui::{
    App, Bounds, Context, EventEmitter, IntoElement, Pixels, Rgba, Size, Task, canvas, div,
    prelude::*, px,
};
use qaraoke_plugins::{
    DrawsOn, Line, gray_of,
    script::{
        self, Area, Clock, Copies, Event, Layer, Look, Lyrics, Moment, Rgb, Script, Source, Wanted,
        What, Words,
    },
};
use qaraoke_song::Beat;

use crate::{
    background,
    shapes::{self, Images, Letters, Shapes, Step},
    theme,
    words::{self, Text},
};

/// How many can lie on top.
const MOST_ON_TOP: usize = 4;

/// A script of a package, with all that it needs.
#[derive(Clone)]
pub struct Ready {
    /// The SHA-256 of its package.
    pub hash: String,
    /// The same for every version of it.
    pub id: String,
    pub name: Line,
    pub on: DrawsOn,
    pub source: Source,
    pub images: Vec<Images>,
}

pub enum ScriptsEvent {
    /// One was stopped until the next song.
    Stopped {
        /// Says which one and why.
        sentence: Text<String>,
        /// Only the kind of the reason, for the log.
        kind: &'static str,
    },
}

/// What is on the stage at a moment.
pub struct Seen<'a> {
    pub position: Duration,
    pub is_moving: bool,
    pub room: Size<Pixels>,
    /// How many pixels of the screen there are in one of the window.
    pub scale: f32,
    /// The number, the first moment and the words of the line that is on.
    pub line: Option<(usize, Duration, &'a str)>,
    pub beat: Option<Beat>,
}

/// What the stage has to know of the scripts for a frame.
pub struct Frame {
    /// Where the script that has the stage puts them.
    pub lyrics: Lyrics,
    pub sung: Rgba,
    pub rest: Rgba,
    /// One of them has the background, in the place of the picture that somebody chose.
    pub has_background: bool,
    /// Something is held back, so there has to be another frame soon.
    pub is_held: bool,
}

struct Song {
    title: String,
    singer: String,
    /// How many there were before.
    number: u32,
}

struct On {
    /// Never the same for two of them.
    owner: usize,
    ready: Ready,
    looked_at: Arc<[Copies]>,
    /// None before its first song.
    script: Option<Script>,
    /// The number of the song that it knows, with what it knows of that.
    song: Option<u32>,
    width: f32,
    singer: String,
    line: Option<(usize, String)>,
    beat: Option<Duration>,
    /// Somebody was told that it was stopped.
    is_end_told: bool,
    shapes: Shapes,
}

pub struct Scripts {
    clock: Clock,
    /// In the order in which they were turned on.
    on: Vec<On>,
    last_owner: usize,
    song: Option<Song>,
    /// How many songs there were.
    songs: u32,
    /// The last place in it that was seen.
    position: Duration,
    look: Look,
    letters: Letters,
    /// The start of the real time that the guard against flashes has.
    began: Instant,
    news: Sender<()>,
    _listening: Task<()>,
}

impl EventEmitter<ScriptsEvent> for Scripts {}

impl Scripts {
    /// The guard against flashes looks at other points for each `seed`. See [`seed`].
    pub fn new(clock: Clock, seed: u64, cx: &mut Context<Self>) -> Self {
        let (news, heard) = async_channel::bounded(1);
        let listening = cx.spawn(async move |this, cx| {
            while heard.recv().await.is_ok() {
                let _ = this.update(cx, Self::hear_news);
            }
        });
        Self {
            clock,
            on: Vec::new(),
            last_owner: 0,
            song: None,
            songs: 0,
            position: Duration::ZERO,
            look: Look::new(seed),
            letters: Letters::default(),
            began: cx.background_executor().now(),
            news,
            _listening: listening,
        }
    }

    /// A new picture is seen also while the song stands still.
    fn hear_news(&mut self, cx: &mut Context<Self>) {
        for on in &mut self.on {
            let end = on.script.as_ref().and_then(Script::end);
            if let Some(end) = end.filter(|_| !on.is_end_told) {
                on.is_end_told = true;
                cx.emit(ScriptsEvent::Stopped {
                    sentence: words::script_stopped(&on.ready.name, &end),
                    kind: end.kind(),
                });
            }
        }
        cx.notify();
    }

    /// Whether there is room for this one, with what it takes the place of.
    pub fn has_room(&self, ready: &Ready) -> bool {
        let others = self
            .on
            .iter()
            .filter(|on| on.ready.on == DrawsOn::Top && !ready.takes_the_place_of(&on.ready));
        ready.on != DrawsOn::Top || others.count() < MOST_ON_TOP
    }

    /// The one before on the same place goes, and so does another version of the same package. Ask [`Scripts::has_room`] first.
    pub fn turn_on(&mut self, ready: Ready, cx: &mut Context<Self>) {
        self.on.retain(|on| !ready.takes_the_place_of(&on.ready));
        self.last_owner += 1;
        let looked_at = ready.images.iter().map(|image| image.looked_at.clone());
        self.on.push(On {
            owner: self.last_owner,
            looked_at: looked_at.collect(),
            ready,
            script: None,
            song: None,
            width: 0.,
            singer: String::new(),
            line: None,
            beat: None,
            is_end_told: false,
            shapes: Shapes::default(),
        });
        cx.notify();
    }

    pub fn turn_off(&mut self, hash: &str, cx: &mut Context<Self>) {
        self.on.retain(|on| on.ready.hash != hash);
        cx.notify();
    }

    /// From the lowest to the highest. The ones on top keep the order in which they were turned on.
    fn in_order(&self) -> impl Iterator<Item = &On> {
        let mut order: Vec<_> = self.on.iter().collect();
        order.sort_by_key(|on| match on.ready.on {
            DrawsOn::Background => 0,
            DrawsOn::Stage => 1,
            DrawsOn::Top => 2,
        });
        order.into_iter()
    }

    #[cfg(test)]
    pub fn names(&self) -> Vec<String> {
        let names = self.in_order().map(|on| on.ready.name.english.clone());
        names.collect()
    }

    #[cfg(test)]
    pub fn picture_of(&self, name: &str) -> Option<Arc<script::Picture>> {
        let on = self.on.iter().find(|on| on.ready.name.english == name)?;
        on.script.as_ref()?.picture()
    }

    #[cfg(test)]
    pub fn shown(&self) -> &script::Shown {
        self.look.shown()
    }

    /// Every script has answered all that it was told. For tests and measurements.
    pub fn are_idle(&self) -> bool {
        let mut scripts = self.on.iter().map(|on| on.script.as_ref());
        scripts.all(|script| script.is_some_and(Script::is_idle))
    }

    pub fn are_on(&self) -> bool {
        !self.on.is_empty()
    }

    /// Something of them is on the stage.
    pub fn are_seen(&self) -> bool {
        // Nobody asks for what is shown after the last one was turned off.
        self.are_on() && !self.look.shown().layers.is_empty()
    }

    /// How many shapes were drawn in the last frame. For measurements.
    pub fn shapes(&self) -> usize {
        self.look.shown().drawn.iter().map(Vec::len).sum()
    }

    /// How many are stopped until the next song.
    pub fn stopped(&self) -> usize {
        let scripts = self.on.iter().filter_map(|on| on.script.as_ref());
        scripts.filter(|script| script.end().is_some()).count()
    }

    /// One that was stopped begins again with this song.
    pub fn begin_song(&mut self, title: String, singer: Option<String>, cx: &mut Context<Self>) {
        self.song = Some(Song {
            title,
            singer: singer.unwrap_or_default(),
            number: self.songs,
        });
        self.songs += 1;
        // Until the stage shows it, nobody has seen another place in it.
        self.position = Duration::ZERO;
        self.look.begin_song();
        cx.notify();
    }

    /// Somebody deleted the name of who sings.
    pub fn forget_singer(&mut self, cx: &mut Context<Self>) {
        if let Some(song) = self.song.as_mut().filter(|song| !song.singer.is_empty()) {
            song.singer.clear();
            cx.notify();
        }
    }

    /// The song has ended with this score.
    pub fn tell_points(&self, points: u8) {
        let Some(song) = &self.song else {
            // untested: a song that has ended has begun
            return;
        };
        let number = song.number;
        let what = What::Points { points, number };
        for script in self.on.iter().filter_map(|on| on.script.as_ref()) {
            script.tell(Event {
                at: self.position,
                what: what.clone(),
            });
        }
    }

    /// Tells the scripts what is new, and takes their pictures. `words` says where the lyrics and what is at the top are when a script puts
    /// the lyrics there. `None` without a script, and then everything is as it always was.
    pub fn follow(
        &mut self,
        seen: &Seen,
        mut words: impl FnMut(&Lyrics) -> [Option<Bounds<Pixels>>; 2],
        cx: &mut App,
    ) -> Option<Frame> {
        let song = self.song.as_ref()?;
        self.position = seen.position;
        let unit = seen.room.height / 100.;
        let width = seen.room.width / unit;
        for on in &mut self.on {
            on.tell(seen, song, width, &self.clock, &self.news);
        }
        let layers: Vec<_> = self.in_order().filter_map(On::layer).collect();
        let has_background = |layers: &[Layer]| {
            let background = self.on.iter().find(|on| on.ready.on == DrawsOn::Background);
            background.is_some_and(|on| layers.iter().any(|layer| layer.owner == on.owner))
        };
        let bearable = theme::brightest_behind(cx);
        let below = color_below(has_background(&layers), cx);
        let wanted = Wanted {
            layers,
            moment: Moment {
                at: seen.position,
                is_still: cx.reduce_motion(),
            },
            is_moving: seen.is_moving,
            screen: shapes::screen(seen.room, seen.scale),
            below,
        };
        let now = cx.background_executor().now() - self.began;
        let words = |lyrics: &Lyrics| {
            let [lyrics, top] = words(lyrics).map(|bounds| bounds.map(|it| area(it, unit)));
            Words { lyrics, top }
        };
        let shown = self.look.follow(wanted, words, bearable, now);
        let usual = [theme::accent(cx), theme::text(cx)].map(|it| [it.r, it.g, it.b]);
        let [sung, rest] =
            script::colors(&shown.lyrics, usual, bearable).map(|[r, g, b]| Rgba { r, g, b, a: 1. });
        Some(Frame {
            lyrics: shown.lyrics,
            sung,
            rest,
            has_background: has_background(&shown.layers),
            is_held: shown.is_held,
        })
    }

    fn prepare(
        &mut self,
        area: Bounds<Pixels>,
        window: &mut gpui::Window,
        cx: &mut App,
    ) -> Vec<Step> {
        let shown = self.look.shown();
        let mut steps = Vec::new();
        for (layer, drawn) in shown.layers.iter().zip(&shown.drawn) {
            // Somebody may have turned it off since.
            let Some(on) = self.on.iter_mut().find(|on| on.owner == layer.owner) else {
                // untested: another frame comes before anybody sees that
                continue;
            };
            let all = layer.picture.at(shown.moment);
            let drawn: Vec<_> = drawn.iter().map(|number| all[*number]).collect();
            let sheet = shapes::Sheet {
                picture: &layer.picture,
                drawn: &drawn,
                images: &on.ready.images,
                area,
            };
            let made = on.shapes.prepare(&sheet, &mut self.letters, window, cx);
            steps.extend(made);
        }
        steps
    }

    /// The dark places behind the texts of the app. One that is not dark would take as long to draw.
    fn shades(&self, room: Size<Pixels>) -> impl Iterator<Item = gpui::Div> {
        let unit = room.height / 100.;
        let shaded = self.look.shown().shaded.into_iter();
        // untested: one that is not dark looks the same, and only takes time
        let shaded = shaded.filter_map(|(area, shade)| Some((area.filter(|_| shade > 0.)?, shade)));
        shaded.map(move |([left, top, right, bottom], shade)| {
            div()
                .absolute()
                .left(unit * left)
                .top(unit * top)
                .w(unit * (right - left))
                .h(unit * (bottom - top))
                .bg(gpui::black().opacity(shade))
        })
    }
}

/// Another one at each start of the app, so that nobody who writes a script knows where the guard against flashes looks.
pub fn seed() -> u64 {
    // untested: the tests draw the same picture each time
    let of_tests = cfg!(test).then_some(0);
    // untested: the standard library takes it from the system
    of_tests.unwrap_or_else(|| RandomState::new().hash_one(()))
}

/// All that the scripts draw, with the darkness behind the texts of the app. After [`Scripts::follow`].
pub fn layers(
    scripts: &gpui::Entity<Scripts>,
    room: Size<Pixels>,
    cx: &App,
) -> impl IntoElement + use<> {
    let (of_prepaint, shades) = (scripts.clone(), scripts.read(cx).shades(room));
    let shades: Vec<_> = shades.collect();
    let shapes = canvas(
        move |area, window, cx| {
            of_prepaint.update(cx, |scripts, cx| scripts.prepare(area, window, cx))
        },
        |area, steps, window, cx| shapes::paint(steps, area, window, cx),
    );
    div()
        .absolute()
        .top_0()
        .left_0()
        .w(room.width.max(px(0.)))
        .h(room.height.max(px(0.)))
        .child(shapes.size_full())
        .children(shades)
}

/// What is behind all scripts. A picture there is dark enough for every text, and nobody knows more of it here.
fn color_below(has_background: bool, cx: &App) -> Rgb {
    if background::has_picture_behind(cx) && !has_background {
        return [gray_of(theme::brightest_behind(cx)); 3];
    }
    let Rgba { r, g, b, .. } = theme::background(cx);
    [r, g, b]
}

fn area(bounds: Bounds<Pixels>, unit: Pixels) -> Area {
    [
        bounds.left() / unit,
        bounds.top() / unit,
        bounds.right() / unit,
        bounds.bottom() / unit,
    ]
}

impl Ready {
    fn takes_the_place_of(&self, other: &Self) -> bool {
        let is_alone = self.on != DrawsOn::Top && self.on == other.on;
        is_alone || self.id == other.id
    }
}

impl On {
    fn tell(&mut self, seen: &Seen, song: &Song, width: f32, clock: &Clock, news: &Sender<()>) {
        let at = seen.position;
        let is_new_song = self.song != Some(song.number);
        let has_ended = |script: &Script| script.end().is_some();
        if is_new_song && self.script.as_ref().is_none_or(has_ended) {
            let news = news.clone();
            // When one is on its way already, that one is enough.
            let tell = move || _ = news.try_send(());
            let source = self.ready.source.clone();
            self.script = Some(Script::start(source, clock.clone(), tell));
            self.is_end_told = false;
        }
        let Some(script) = &self.script else {
            // untested: there is one since its first song
            return;
        };
        let tell = |at, what| script.tell(Event { at, what });
        if is_new_song || self.width != width || self.singer != song.singer {
            let what = What::Start {
                width,
                title: song.title.clone(),
                number: song.number,
                singer: song.singer.clone(),
                is_new_song,
            };
            tell(at, what);
            self.width = width;
            self.singer.clone_from(&song.singer);
        }
        if is_new_song {
            (self.song, self.line, self.beat) = (Some(song.number), None, None);
        }
        let known = self
            .line
            .as_ref()
            .map(|(line, text)| (*line, text.as_str()));
        if let Some((line, start, text)) = seen.line
            && known != Some((line, text))
        {
            let text = text.to_owned();
            self.line = Some((line, text.clone()));
            tell(start, What::Line { line, text });
        }
        if let Some(beat) = seen.beat
            && self.beat != Some(beat.start)
        {
            self.beat = Some(beat.start);
            let every = (beat.end - beat.start).max(Duration::from_millis(1));
            let Beat {
                beat, bar, start, ..
            } = beat;
            tell(start, What::Beat { beat, bar, every });
        }
    }

    fn layer(&self) -> Option<Layer> {
        Some(Layer {
            owner: self.owner,
            picture: self.script.as_ref()?.picture()?,
            images: self.looked_at.clone(),
            has_lyrics: self.ready.on == DrawsOn::Stage,
        })
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;
    use qaraoke_plugins::{linear, luminance};

    use super::*;

    #[test]
    fn a_picture_is_as_bright_as_a_text_bears_unless_a_script_is_in_its_place() {
        let cx = TestAppContext::single();
        cx.update(|cx| {
            let light = |has_background| luminance(color_below(has_background, cx).map(linear));
            let night = light(false);
            assert!(night < 0.01, "{night}");
            assert_eq!(light(true), night);
            let picture = image::RgbaImage::new(1, 1);
            background::show_look(Some(background::for_display(picture)), cx);
            let light = |has_background| luminance(color_below(has_background, cx).map(linear));
            let bright = light(false);
            assert!((bright - theme::brightest_behind(cx)).abs() < 1e-4);
            assert!(bright > night);
            assert_eq!(light(true), night);
        });
    }
}
