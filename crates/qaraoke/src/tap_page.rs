//! The page for somebody who puts words on a MIDI file: it asks for the music, takes the words, and gives each piece
//! its time from the keys while the music plays.

use std::{path::PathBuf, sync::Arc, time::Duration};

use gpui::{
    App, ClipboardKind, Context, Div, Entity, Font, FontWeight, Pixels, Render, Rgba, ScrollHandle,
    Size, Subscription, Task, Window, div, prelude::*, relative, size,
};
use qaraoke_engine::Speed;
use qaraoke_song::{Music, SongError, SplitLine, SplitLyrics, TappedLyrics};

use crate::{
    countdown,
    host::{Host, HostEvent},
    picker::rows::{Look, Selection, hint, hints, row},
    player::{Player, Trouble},
    settings_page::ask_for_file,
    stage::{self, Layout, Scene},
    theme,
    words::{self, Text},
};

/// The setting with the path of the file that somebody worked on last.
const LAST: &str = "tapped";

/// More than any song has, in bytes. Someone can paste a whole book.
const MOST_WORDS: usize = 32 * 1024;

const SLOW: u8 = 50;

/// The part of the window that the lyrics are in the middle of. The keys are below it.
const ROOM: f32 = 0.8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Song,
    Words,
    Taps,
}

const STEPS: [(Step, Text); 3] = [
    (Step::Song, words::STEP_SONG),
    (Step::Words, words::STEP_WORDS),
    (Step::Taps, words::STEP_TAPS),
];

/// A file with its music, once that is read.
struct Song {
    path: PathBuf,
    /// The setting with the words and the times for it.
    setting: String,
    music: Arc<Music>,
}

pub struct TapPage {
    host: Entity<Host>,
    player: Entity<Player>,
    step: Step,
    song: Option<Song>,
    reading: Option<Task<()>>,
    work: TappedLyrics,
    /// The line whose splits can be changed, and which of its places for one.
    line: Selection,
    place: usize,
    speed: Speed,
    /// What did not work just now.
    trouble: Option<Text<String>>,
    /// Keeps the place for a split in sight, in a line that is wider than the window.
    pieces: ScrollHandle,
    /// The text size for all lines, with the room that it is for. Gone when the words change.
    lyric_size: Option<(Size<Pixels>, Font, Pixels)>,
    _subscriptions: [Subscription; 2],
}

impl TapPage {
    /// Goes on with the file from last time.
    pub fn new(host: Entity<Host>, player: Entity<Player>, cx: &mut Context<Self>) -> Self {
        let last = host.read(cx).setting(LAST).map(PathBuf::from);
        let mut this = Self {
            _subscriptions: [
                cx.observe(&player, |_, _, cx| cx.notify()),
                // It can tell that nothing is saved.
                cx.subscribe(&host, |_, _, _: &HostEvent, cx| cx.notify()),
            ],
            host,
            player,
            step: Step::Song,
            song: None,
            reading: None,
            work: TappedLyrics::new(SplitLyrics::new("")),
            line: Selection::default(),
            place: 0,
            pieces: ScrollHandle::new(),
            lyric_size: None,
            speed: Speed::default(),
            trouble: None,
        };
        if let Some(last) = last {
            this.open(last, cx);
        }
        this
    }

    fn open(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let file = path.clone();
        let music = cx.background_spawn(async move { Music::open(&file) });
        self.reading = Some(cx.spawn(async move |this, cx| {
            let music = music.await;
            let _ = this.update(cx, |this, cx| this.opened(path, music, cx));
        }));
        cx.notify();
    }

    fn opened(&mut self, path: PathBuf, music: Result<Music, SongError>, cx: &mut Context<Self>) {
        self.reading = None;
        cx.notify();
        let music = match music {
            Ok(music) => Arc::new(music),
            Err(error) => {
                self.trouble = Some(words::trouble(Trouble::Song(error.problem)));
                return;
            }
        };
        // The work is kept under the path, so there has to be one that is text.
        let Some(name) = path.to_str() else {
            self.trouble = Some(words::reason("name").into());
            return;
        };
        let setting = format!("{LAST}:{name}");
        let saved = self.host.update(cx, |host, _| {
            host.set_setting(LAST, name);
            host.setting(&setting).unwrap_or_default().to_owned()
        });
        self.end(cx);
        self.trouble = None;
        self.work = TappedLyrics::from_saved(&saved);
        self.lyric_size = None;
        self.line = Selection::default();
        self.place = 0;
        let has_times = self.work.has_times();
        self.step = if has_times { Step::Taps } else { Step::Words };
        self.song = Some(Song {
            path,
            setting,
            music,
        });
    }

    /// Asks for the file with the music.
    pub fn choose_file(&mut self, cx: &mut Context<Self>) {
        if self.step != Step::Song {
            return;
        }
        let this = cx.weak_entity();
        ask_for_file(cx, move |file, cx| {
            let _ = this.update(cx, |this, cx| this.open(file, cx));
        });
    }

    /// Goes a step on. While the music is there to be heard, it starts and pauses.
    pub fn go_on(&mut self, cx: &mut Context<Self>) {
        self.trouble = None;
        match self.step {
            Step::Song if self.song.is_some() => self.step = Step::Words,
            Step::Song => self.choose_file(cx),
            Step::Words if self.has_words() => self.step = Step::Taps,
            Step::Words => {}
            Step::Taps if self.is_playing(cx) => self.pause(cx),
            Step::Taps => self.play(cx),
        }
        cx.notify();
    }

    /// Goes a step back. Gives whether there was one.
    pub fn go_back(&mut self, cx: &mut Context<Self>) -> bool {
        self.trouble = None;
        self.end(cx);
        cx.notify();
        let before = match self.step {
            Step::Song => return false,
            Step::Words => Step::Song,
            Step::Taps => Step::Words,
        };
        self.step = before;
        true
    }

    /// Takes the music away, before the page goes.
    pub fn end(&mut self, cx: &mut Context<Self>) {
        self.pause(cx);
        self.player.update(cx, Player::end_try_out);
    }

    fn has_words(&self) -> bool {
        !self.work.words().lines().is_empty()
    }

    fn is_playing(&self, cx: &App) -> bool {
        let player = self.player.read(cx);
        player.is_trying() && player.is_playing()
    }

    /// Plays from a little before the next piece.
    fn play(&mut self, cx: &mut Context<Self>) {
        self.play_from(self.work.start(), cx);
    }

    fn play_from(&mut self, at: Duration, cx: &mut Context<Self>) {
        // untested: the last step is only there after a file was opened
        let Some(song) = &self.song else { return };
        let (music, speed) = (song.music.clone(), self.speed);
        self.player
            .update(cx, |player, cx| player.try_out(music, speed, at, cx));
    }

    /// Nobody holds a key for a piece while the music stands still.
    pub fn pause(&mut self, cx: &mut Context<Self>) {
        if self.is_playing(cx) {
            self.let_go(cx);
            self.player.update(cx, Player::pause);
        }
    }

    /// Goes some seconds back or forward in the music that plays, or to another place in the line.
    pub fn move_by(&mut self, by: isize, cx: &mut Context<Self>) {
        match self.step {
            Step::Song => {}
            Step::Words => {
                let last = self.places().len().saturating_sub(1);
                self.place = self.place.saturating_add_signed(by).min(last);
            }
            Step::Taps if self.is_playing(cx) => {
                // The piece ends here, and not where the music goes on.
                self.let_go(cx);
                let go = if by.is_negative() {
                    Player::go_back
                } else {
                    Player::go_forward
                };
                self.player.update(cx, go);
            }
            Step::Taps => {}
        }
        cx.notify();
    }

    /// Goes some lines up or down. While the music plays, the taps say which line it is.
    pub fn move_line(&mut self, by: isize, cx: &mut Context<Self>) {
        match self.step {
            Step::Song => {}
            Step::Words => {
                self.line.move_by(by, self.work.words().lines().len());
                self.place = 0;
            }
            Step::Taps if self.is_playing(cx) => {}
            Step::Taps => {
                let line = self.line_on().saturating_add_signed(by);
                self.work.go_to_line(line);
            }
        }
        cx.notify();
    }

    /// Splits or joins at the place, or gives the next piece its time: what is heard at this moment.
    pub fn press_space(&mut self, cx: &mut Context<Self>) {
        let has_changed = match self.step {
            Step::Song => false,
            Step::Words => {
                let at = self.places().get(self.place).copied();
                at.is_some_and(|at| self.work.toggle_split(self.line.place(), at))
            }
            Step::Taps => {
                let place = self.player.update(cx, |player, _| player.lyric_place());
                self.is_playing(cx) && place.is_moving && self.work.tap(place.position)
            }
        };
        self.changed(has_changed, cx);
    }

    /// The key for a piece is up.
    pub fn let_go(&mut self, cx: &mut Context<Self>) {
        let place = self.player.update(cx, |player, _| player.lyric_place());
        let has_changed = self.work.let_go(place.position);
        self.changed(has_changed, cx);
    }

    /// Takes the times of a line away and goes back to its start.
    pub fn take_line_back(&mut self, cx: &mut Context<Self>) {
        if self.step == Step::Taps
            && let Some(start) = self.work.go_back()
        {
            if self.is_playing(cx) {
                self.play_from(start, cx);
            }
            self.changed(true, cx);
        }
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if self.step == Step::Song || !self.work.undo() {
            return;
        }
        // It may have been the step that put these words in.
        self.lyric_size = None;
        if !self.has_words() {
            self.end(cx);
            self.step = Step::Words;
        } else if self.is_playing(cx) {
            self.play(cx);
        }
        self.line.move_by(0, self.work.words().lines().len());
        self.place = 0;
        self.changed(true, cx);
    }

    /// Half the speed, and back.
    pub fn toggle_speed(&mut self, cx: &mut Context<Self>) {
        if self.step == Step::Taps {
            self.speed = if self.is_slow() {
                Speed::default()
            } else {
                Speed::new(SLOW)
            };
            let speed = self.speed;
            self.player
                .update(cx, |player, cx| player.set_tried_speed(speed, cx));
            cx.notify();
        }
    }

    fn is_slow(&self) -> bool {
        self.speed != Speed::default()
    }

    /// Takes the words that somebody copied, in the place of the ones that are there.
    pub fn paste(&mut self, cx: &mut Context<Self>) {
        if self.step != Step::Words {
            return;
        }
        let copied = cx.read_clipboard(ClipboardKind::Standard);
        let text = copied.and_then(|item| item.text()).unwrap_or_default();
        if text.len() > MOST_WORDS {
            return self.refuse(words::TOO_MANY_WORDS, cx);
        }
        let words = SplitLyrics::new(&text);
        if words.lines().is_empty() {
            return self.refuse(words::NOTHING_COPIED, cx);
        }
        self.set_words(words, cx);
    }

    fn refuse(&mut self, why: Text, cx: &mut Context<Self>) {
        self.trouble = Some(why.into());
        cx.notify();
    }

    /// Takes all words away.
    pub fn remove_words(&mut self, cx: &mut Context<Self>) {
        if self.step == Step::Words {
            self.set_words(SplitLyrics::new(""), cx);
        }
    }

    fn set_words(&mut self, words: SplitLyrics, cx: &mut Context<Self>) {
        self.line = Selection::default();
        self.place = 0;
        self.trouble = None;
        let has_changed = self.work.set_words(words);
        self.lyric_size = None;
        self.changed(has_changed, cx);
    }

    /// Keeps the work after each change, so that nothing is lost whenever the app ends.
    fn changed(&self, has_changed: bool, cx: &mut Context<Self>) {
        if let Some(song) = self.song.as_ref().filter(|_| has_changed) {
            let saved = if self.has_words() {
                self.work.to_saved()
            } else {
                String::new()
            };
            self.host
                .update(cx, |host, _| host.set_setting(&song.setting, &saved));
        }
        cx.notify();
    }

    /// Where the line that is selected can be split.
    fn places(&self) -> Vec<usize> {
        let line = self.work.words().lines().get(self.line.place());
        line.into_iter().flat_map(SplitLine::places).collect()
    }

    /// The line with the next piece, or the last one after that.
    fn line_on(&self) -> usize {
        let last = self.work.words().lines().len().saturating_sub(1);
        self.work.next().map_or(last, |(line, _)| line)
    }

    /// The keys that do something now, the most useful one first.
    fn hints(&self, cx: &App) -> Vec<(&'static str, Text)> {
        let back = (words::ESCAPE_KEY, words::BACK);
        let undo = (words::UNDO_KEY, words::UNDO);
        let paste = (words::PASTE_KEY, words::PASTE);
        let line_back = (words::BACKSPACE_KEY, words::LINE_BACK);
        let speed = if self.is_slow() {
            words::FULL_SPEED
        } else {
            words::HALF_SPEED
        };
        let speed = (words::TAB_KEY, speed);
        match self.step {
            Step::Song if self.song.is_some() => vec![
                (words::ENTER_KEY, words::TO_WORDS),
                (words::ADD_FOLDER_KEY, words::ANOTHER_FILE),
                back,
            ],
            Step::Song => vec![(words::ENTER_KEY, words::CHOOSE_FILE), back],
            Step::Words if self.has_words() => vec![
                (words::ENTER_KEY, words::TO_TAPS),
                (words::UP_DOWN_KEYS, words::LINE),
                (words::ARROW_KEYS, words::PLACE),
                (words::SPACE_KEY, words::SPLIT_OR_JOIN),
                paste,
                (words::REMOVE_KEY, words::REMOVE_WORDS),
                undo,
                back,
            ],
            Step::Words => vec![paste, undo, back],
            Step::Taps if self.is_playing(cx) => {
                let tap = (words::SPACE_KEY, words::TAP);
                let tap = self.work.next().map(|_| tap);
                let more = [
                    (words::ENTER_KEY, words::PAUSE_MUSIC),
                    line_back,
                    (words::ARROW_KEYS, words::FIVE_SECONDS),
                    speed,
                    undo,
                    back,
                ];
                tap.into_iter().chain(more).collect()
            }
            Step::Taps => vec![
                (words::ENTER_KEY, words::PLAY_FROM_LINE),
                (words::UP_DOWN_KEYS, words::LINE),
                line_back,
                speed,
                undo,
                back,
            ],
        }
    }

    /// The sentence over the keys, and whether it is about trouble.
    fn said(&self, cx: &App) -> Option<(Text<String>, bool)> {
        let speaker = self.player.read(cx).trouble();
        let speaker = speaker.filter(|_| self.step == Step::Taps);
        let trouble = self.trouble.clone();
        let not_saved = (!self.host.read(cx).is_saved()).then(|| words::TAPS_NOT_SAVED.into());
        let trouble = trouble.or(not_saved);
        if let Some(trouble) = trouble.or_else(|| speaker.map(words::trouble)) {
            return Some((trouble, true));
        }
        let is_done = self.step == Step::Taps && self.work.is_done();
        is_done.then(|| (words::ALL_TAPPED.into(), false))
    }

    /// What stands in the middle while there is no list and no line.
    fn invitation(&self) -> Text<String> {
        match (&self.song, self.step) {
            _ if self.reading.is_some() => words::OPENING.into(),
            (Some(song), Step::Song) => {
                let name = song.path.file_stem().unwrap_or_default();
                name.to_string_lossy().into_owned().into()
            }
            (None, _) => words::CHOOSE_MUSIC.into(),
            (Some(_), _) => words::PASTE_WORDS.into(),
        }
    }
}

impl Render for TapPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let text_size = theme::text_size(viewport);
        let head = self.render_head(viewport, cx);
        let screen = div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(theme::background(cx))
            .text_color(theme::text(cx))
            .font(theme::text_font(cx))
            .text_size(text_size)
            .line_height(relative(theme::LINE_HEIGHT));
        let body = div().flex_1().min_h_0();
        let body = match self.step {
            Step::Words if self.has_words() => {
                let lines = self.work.words().lines().len();
                let row = move |this: &Self, line, cx: &Context<Self>| {
                    this.render_line(line, text_size, cx)
                };
                body.py(text_size / 2.)
                    .child(self.line.render("line", lines, cx, row))
            }
            // It is drawn on the whole window, below the rest.
            Step::Taps => {
                let scene = self.scene(viewport, window, cx);
                let lyrics = div().absolute().inset_0().size_full();
                return screen
                    .child(lyrics.child(scene.paint(cx)))
                    .child(head)
                    .child(body)
                    .child(self.render_foot(text_size, cx));
            }
            _ => body
                .flex()
                .items_center()
                .justify_center()
                .px(text_size)
                .text_center()
                .text_size(text_size * 1.5)
                .child(
                    div()
                        .debug_selector(|| "invitation".to_owned())
                        .child(self.invitation().get(cx)),
                ),
        };
        screen
            .child(head)
            .child(body)
            .child(self.render_foot(text_size, cx))
    }
}

impl TapPage {
    /// The three steps, and where the music is.
    fn render_head(&self, window: Size<Pixels>, cx: &mut Context<Self>) -> gpui::Div {
        let text_size = theme::text_size(window);
        let steps = STEPS.iter().enumerate().map(|(number, &(step, name))| {
            let is_on = step == self.step;
            div()
                .debug_selector(|| format!("step {number}"))
                .text_color(if is_on {
                    theme::text(cx)
                } else {
                    theme::muted(cx)
                })
                .when(is_on, |name| name.font_weight(FontWeight::BOLD))
                .child(name.get(cx))
        });
        div()
            .flex_none()
            .debug_selector(|| "steps".to_owned())
            .flex()
            .gap(text_size)
            .p(text_size)
            .pr(countdown::corner(window))
            .bg(theme::surface(cx))
            .children(steps)
            .children(self.music_text(cx).map(|text| {
                let text = div().ml_auto().child(text.get(cx));
                text.text_color(theme::muted(cx))
            }))
    }

    /// The speed and the place of the music.
    fn music_text(&self, cx: &mut Context<Self>) -> Option<Text<String>> {
        let song = self.song.as_ref().filter(|_| self.step == Step::Taps)?;
        let is_playing = self.is_playing(cx);
        let place = self.player.update(cx, |player, _| player.place().position);
        let place = words::place(place, song.music.duration(), is_playing);
        let speed = words::speed(self.speed.percent());
        Some(Text {
            thai: format!("{}  {}", speed.thai, place.thai),
            english: format!("{}  {}", speed.english, place.english),
        })
    }

    /// The size of all lines, so that it stays the same from one line to the next.
    fn lyric_size(&mut self, room: Size<Pixels>, font: &Font, on: &Window) -> Pixels {
        let known = self.lyric_size.take();
        // untested: without this, the size is only worked out once more
        let known = known.filter(|(of, with, _)| *of == room && with == font);
        let (_, _, text_size) = self.lyric_size.insert(known.unwrap_or_else(|| {
            let texts = self.work.words().lines().iter().map(SplitLine::text);
            let text_size = stage::text_size(texts, room, font, on.text_system());
            (room, font.clone(), text_size)
        }));
        *text_size
    }

    /// The line with the next piece, as on the stage.
    fn scene(&mut self, window: Size<Pixels>, on: &Window, cx: &App) -> Scene {
        let room = size(window.width, window.height * ROOM);
        let font = theme::text_font(cx);
        let text_size = self.lyric_size(room, &font, on);
        // Only the lines in sight, because there can be ten thousand and this is drawn a few times a second.
        let lines = &self.work.words().lines()[self.line_on()..];
        let texts = lines.iter().take(2).map(SplitLine::text);
        let layout = Layout::new(texts, room, text_size, font, on.text_system());
        let line = &lines[0];
        let done = self.work.next().map_or(usize::MAX, |(_, piece)| piece);
        let sung = line.pieces().take(done).map(str::len).sum();
        let next = line.pieces().nth(done);
        let next = next.map_or(0, |piece| piece.trim_end().len());
        Scene::new(&layout, 0, sung).with_mark(sung..sung + next)
    }

    /// The pieces of a line apart from each other, with the place for a split in the selected one.
    fn render_line(
        &self,
        line: usize,
        text_size: Pixels,
        cx: &Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let is_selected = line == self.line.place();
        let look = Look::new(is_selected, true);
        let click = |this: &mut Self, line, cx: &mut Context<Self>| {
            this.line.select(line);
            this.place = 0;
            cx.notify();
        };
        let places = self.places();
        let place = places.get(self.place).filter(|_| is_selected).copied();
        let color = look.color(theme::text(cx), cx);
        let part = |text: &str| {
            div()
                .flex_none()
                .border_b_2()
                .border_color(look.color(theme::muted(cx), cx))
                .child(text.to_owned())
        };
        // The row can only scroll to a child of its own, so the bar is one, and not inside of its piece.
        let mut parts = Vec::new();
        let mut at = 0;
        for piece in self.work.words().lines()[line].pieces() {
            let start = at;
            at += piece.len();
            let cursor = place.filter(|place| (start..at).contains(place));
            let (before, after) = piece.split_at(cursor.map_or(0, |place| place - start));
            if cursor.is_some() {
                parts.push(part(before));
                self.pieces.scroll_to_item(parts.len());
                parts.push(render_place(text_size, color));
            }
            parts.push(part(after.trim_end()).mr(text_size / 3.));
        }
        row(line, look, text_size, cx, click, Self::go_on)
            .gap_0()
            .overflow_hidden()
            .when(is_selected, |row| {
                let mut row = row.overflow_x_scroll().track_scroll(&self.pieces);
                // The wheel is for the list.
                row.style().restrict_scroll_to_axis = Some(true);
                row
            })
            .text_color(color)
            .children(parts)
    }

    fn render_foot(&self, text_size: Pixels, cx: &App) -> impl IntoElement + use<> {
        let said = self.said(cx).map(|(text, is_trouble)| {
            let color = if is_trouble {
                theme::danger(cx)
            } else {
                theme::text(cx)
            };
            div().text_color(color).child(text.get(cx))
        });
        let keys = self.hints(cx).into_iter();
        let keys = keys.map(|(key, does)| hint(key, does.get(cx), cx));
        div()
            .flex_none()
            .debug_selector(|| "foot".to_owned())
            .px(text_size)
            .py(text_size / 2.)
            .children(said)
            .child(hints(text_size).children(keys))
    }
}

/// The bar at the place for a split. It takes no room for what is around it, but scrolls into sight together with that.
fn render_place(text_size: Pixels, color: Rgba) -> Div {
    let around = text_size * 3.;
    let bar = div()
        .debug_selector(|| "place".to_owned())
        .w(text_size / 8.)
        .bg(color);
    div().flex().flex_none().px(around).mx(-around).child(bar)
}

/// What the tests of the window look at.
#[cfg(test)]
impl TapPage {
    pub fn step(&self) -> Step {
        self.step
    }

    pub fn work(&self) -> &TappedLyrics {
        &self.work
    }

    /// What it says in the middle, over the keys and next to the steps.
    pub fn texts(&mut self, cx: &mut Context<Self>) -> [Option<String>; 3] {
        let said = self.said(cx).map(|(text, _)| text.get(cx));
        let music = self.music_text(cx).map(|text| text.get(cx));
        [Some(self.invitation().get(cx)), said, music]
    }

    pub fn keys(&self, cx: &App) -> Vec<&'static str> {
        self.hints(cx).into_iter().map(|(key, _)| key).collect()
    }
}
