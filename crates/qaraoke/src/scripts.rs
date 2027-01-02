//! The scripts that are on: what they hear, and what is seen of them. docs/architecture.md, Scripts, says how that goes.
//!
//! The window says what happens at the party, and the stage asks once for each frame. Nothing here waits for a script, and nothing
//! that one asks for is done here: `main_window/acts.rs` does that.

use std::{
    hash::{BuildHasher, RandomState},
    mem,
    sync::Arc,
    time::{Duration, Instant},
};

use async_channel::Sender;
use gpui::{
    App, Bounds, Context, EventEmitter, IntoElement, Pixels, Rgba, Size, Task, canvas, div,
    prelude::*, px,
};
use qaraoke_engine::Clip;
use qaraoke_plugins::{
    DrawsOn, Line, gray_of,
    script::{
        self, Act, Area, Clock, Copies, Event, Found, FreeKey, Layer, Look, Lyrics, Miss, Mistake,
        Moment, OnPhones, Picture, Rgb, Script, Source, Tuning, Waiting, Wanted, What, Why, Words,
        pieces,
    },
};
use qaraoke_song::{Beat, LyricLine};
use serde_json::{Map, Value};

use crate::{
    background,
    shapes::{self, Images, Letters, Shapes, Step},
    theme,
    words::{self, Text},
};

/// The shortest time between two things that a script hears of the microphone.
const VOICE_PAUSE: Duration = Duration::from_millis(100);

/// How long it takes until something to remember is kept, so that a script that changes it all the time keeps no disk busy.
const KEEP_AFTER: Duration = Duration::from_secs(2);

/// The shape of a television, until somebody has seen a window.
const USUAL_WIDTH: f32 = 178.;

/// What somebody said yes to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Allowed {
    /// To hear what the microphone hears.
    pub voice: bool,
    /// To have something on the phones of guests.
    pub phones: bool,
}

/// A script of a package, with all that it needs.
#[derive(Clone)]
pub struct Ready {
    /// The SHA-256 of its package.
    pub hash: String,
    pub name: Line,
    pub on: DrawsOn,
    pub source: Source,
    pub images: Vec<Images>,
    pub sounds: Vec<Arc<Clip>>,
    /// What somebody answered to the questions of its package.
    pub settings: Map<String, Value>,
    /// What it asked for with `remember` last, or null.
    pub remembered: Value,
    pub allowed: Allowed,
}

pub enum ScriptsEvent {
    /// One was stopped until the next song.
    Stopped {
        /// Says which one and why.
        sentence: Text<String>,
        /// Only the kind of the reason, for the log.
        kind: &'static str,
    },
    /// The one with this hash wants to do something.
    Wants { hash: String, acts: Vec<Act> },
    /// The one with this hash has something to remember.
    Remembers { hash: String, value: Value },
    /// One with these sounds was turned off.
    Left { sounds: Vec<Arc<Clip>> },
}

/// What is on the stage at a moment.
pub struct Seen<'a> {
    pub position: Duration,
    pub is_moving: bool,
    pub room: Size<Pixels>,
    /// How many pixels of the screen there are in one of the window.
    pub scale: f32,
    /// The line that is on, with its number.
    pub line: Option<(usize, &'a LyricLine)>,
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

/// The song that is on. A text that is not known is empty.
#[derive(Clone, Debug, Default)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub singer: String,
    /// At its own speed.
    pub length: Duration,
}

/// A song that waits in the queue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Queued {
    pub id: u64,
    pub title: String,
    pub artist: String,
    pub singer: String,
    /// The hash of the script that put it there.
    pub by: Option<String>,
}

/// What a script knows besides the song itself.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Party {
    tuning: Tuning,
    is_playing: bool,
    /// The first ones that wait, and how many there are.
    queue: (Arc<[Queued]>, usize),
}

impl Default for Party {
    /// As a script takes it for granted when it begins.
    fn default() -> Self {
        Self {
            tuning: Tuning::default(),
            is_playing: true,
            queue: (Arc::new([]), 0),
        }
    }
}

/// When something happens: the place in the song, and the time on the clock of the app.
#[derive(Clone, Copy)]
struct At {
    at: Duration,
    now: Duration,
}

/// So many starts and ends of the evening are told again to a script that was changed.
const MOST_PAST: usize = 400;

struct On {
    /// Never the same for two of them.
    owner: usize,
    /// The owner that its script began with. That one goes on when only the pictures of its package change.
    script_of: usize,
    ready: Ready,
    looked_at: Arc<[Copies]>,
    /// None after it was turned off.
    script: Option<Script>,
    knows: Party,
    /// It has heard of the queue. That comes first of all without a song, also when nobody waits, so that it can ask for something.
    knows_queue: bool,
    /// The keys that it wants to hear.
    keys: Vec<FreeKey>,
    /// What it wants on the phones of guests.
    phones: OnPhones,
    /// Waits for the time at which it wants to wake.
    waking: Option<Task<()>>,
    /// Waits until what it remembers is kept.
    keeping: Option<Task<()>>,
    /// The last picture of the one before, when it began anew in the middle of a song. It stays until there is another one, or
    /// the stage would be empty for a moment.
    before: Option<Arc<Picture>>,
    /// The one that was there before somebody changed the package. It is seen until this one has answered, with its own images.
    old: Option<Box<Self>>,
    /// The shape of the screen in its last start.
    width: f32,
    line: Option<(usize, LyricLine)>,
    beat: Option<Duration>,
    /// Somebody was told that it was stopped.
    is_end_told: bool,
    shapes: Shapes,
}

pub struct Scripts {
    clock: Clock,
    /// In the order in which they were turned on.
    on: Vec<On>,
    /// Those that were turned off while the guard against flashes still holds a picture of them. They hear nothing any more.
    leaving: Vec<On>,
    last_owner: usize,
    /// The one that is on.
    song: Option<Song>,
    /// How many songs there were, with that one.
    songs: u32,
    party: Party,
    /// The height is 100.
    width: f32,
    voice_at: Option<Instant>,
    /// The last place in it that was seen.
    position: Duration,
    /// The starts and the ends of the evening, for a script that is changed while somebody makes it. `None` when nobody does.
    past: Option<Vec<Event>>,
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
            leaving: Vec::new(),
            last_owner: 0,
            song: None,
            songs: 0,
            party: Party::default(),
            width: USUAL_WIDTH,
            voice_at: None,
            position: Duration::ZERO,
            past: None,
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
            on.take_asks(cx);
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

    /// Who has to go for another one is not decided here.
    pub fn turn_on(&mut self, ready: Ready, cx: &mut Context<Self>) {
        self.last_owner += 1;
        let hash = ready.hash.clone();
        let mut new = On::new(self.last_owner, ready);
        let same = self.on.iter().position(|on| on.ready.hash == hash);
        if let Some(same) = same.filter(|_| self.past.is_some()) {
            let mut old = self.on.remove(same);
            old.say_goodbye(cx);
            new = old.changed_to(new);
        }
        self.let_go(|on| on.ready.hash == hash, cx);
        if new.script.is_none() {
            self.begin_script(&mut new, cx);
        }
        self.on.push(new);
        cx.notify();
    }

    /// Somebody makes a package. From now on, one that comes with the hash of one that is on is a change of it: it remembers the
    /// evening, and the picture stays until it has answered.
    pub fn begin_trying(&mut self) {
        self.past = Some(Vec::new());
    }

    /// The package of this one was changed, and has another hash now.
    pub fn rename(&mut self, old: &str, new: &str) {
        let on = self.on.iter_mut().find(|on| on.ready.hash == old);
        if let Some(on) = on {
            new.clone_into(&mut on.ready.hash);
        }
    }

    /// The last thing that went wrong in a script that is on.
    pub fn mistake(&self) -> Option<Mistake> {
        let mut scripts = self.on.iter().filter_map(|on| on.script.as_ref());
        scripts.find_map(Script::mistake)
    }

    /// What a script would hear if it were turned on now with these answers and this to remember: the evening so far, and the song
    /// that is on. Without a song, it is one that nobody sings.
    pub fn told_to_new(
        &self,
        settings: &Map<String, Value>,
        remembered: &Value,
        cx: &App,
    ) -> Vec<Event> {
        let mut events = self.past_before(settings);
        let At { at, now } = self.at(cx);
        let nobody = Song::default();
        let song = self.song.as_ref().unwrap_or(&nobody);
        let what = self.start(song, settings.clone(), remembered.clone(), true);
        events.push(Event { at, now, what });
        let line = self.on.first().and_then(|on| on.line.as_ref());
        events.extend(line.map(|(number, line)| line_event(*number, line, now)));
        events
    }

    fn start(
        &self,
        song: &Song,
        settings: Map<String, Value>,
        remembered: Value,
        is_new_song: bool,
    ) -> What {
        // Without a song, it is for the one that comes next.
        let number = if self.song.is_some() {
            self.number()
        } else {
            self.songs
        };
        What::Start {
            width: self.width,
            title: song.title.clone(),
            artist: song.artist.clone(),
            length: song.length,
            tuning: self.party.tuning,
            number,
            singer: song.singer.clone(),
            settings,
            remembered,
            is_new_song,
        }
    }

    /// The evening without the song that is on, which a script hears after it.
    fn past_before(&self, settings: &Map<String, Value>) -> Vec<Event> {
        let mut past = self.past.clone().unwrap_or_default();
        if self.song.is_some() {
            // Its start is the last thing that was kept.
            past.pop();
        }
        for event in &mut past {
            if let What::Start { settings: old, .. } = &mut event.what {
                old.clone_from(settings);
            }
        }
        past
    }

    fn keep_past(&mut self, what: What, cx: &App) {
        let At { at, now } = self.at(cx);
        if let Some(past) = &mut self.past {
            past.push(Event { at, now, what });
            let more = past.len().saturating_sub(MOST_PAST);
            past.drain(..more);
        }
    }

    pub fn turn_off(&mut self, hash: &str, cx: &mut Context<Self>) {
        self.let_go(|on| on.ready.hash == hash, cx);
        cx.notify();
    }

    pub fn turn_all_off(&mut self, cx: &mut Context<Self>) {
        self.let_go(|_| true, cx);
        cx.notify();
    }

    /// Stops these at once. Only one that the guard shows is kept, because its pictures take memory, and without a stage nothing
    /// else would let go of it.
    fn let_go(&mut self, is_one: impl Fn(&On) -> bool, cx: &mut Context<Self>) {
        for mut on in self.on.extract_if(.., |on| is_one(on)) {
            on.stop();
            on.say_goodbye(cx);
            let shown = &self.look.shown().layers;
            let all = on.with_old().into_iter();
            self.leaving.extend(all.filter(|on| on.is_in(shown)));
        }
        // Without any, the stage draws nothing of them.
        if self.on.is_empty() {
            self.leaving.clear();
        }
    }

    pub fn has(&self, hash: &str) -> bool {
        self.on.iter().any(|on| on.ready.hash == hash)
    }

    /// Puts them in the order of these hashes, whichever was read first.
    pub fn arrange(&mut self, hashes: &[&str], cx: &mut Context<Self>) {
        let place = |on: &On| hashes.iter().position(|hash| *hash == on.ready.hash);
        self.on.sort_by_key(place);
        cx.notify();
    }

    /// One with other answers than before begins anew, also in the middle of a song.
    pub fn set_settings(
        &mut self,
        hash: &str,
        settings: Map<String, Value>,
        cx: &mut Context<Self>,
    ) {
        let mut all = mem::take(&mut self.on);
        let has_others = |on: &&mut On| on.ready.hash == hash && on.ready.settings != settings;
        if let Some(on) = all.iter_mut().find(has_others) {
            on.ready.settings = settings;
            // The last picture stays until there is another one.
            let last = on.script.as_ref().and_then(Script::picture);
            on.before = last.or(on.before.take());
            self.begin_script(on, cx);
            cx.notify();
        }
        self.on = all;
    }

    /// Somebody deleted this name. All of them begin anew, because each may have heard it, and could ask to remember it again. What
    /// they remember goes when the name is in it, and so does every picture, which can have it too. The song and the queue have to
    /// be without it by now.
    pub fn forget_name(&mut self, name: &str, cx: &mut Context<Self>) {
        for event in self.past.iter_mut().flatten() {
            forget_in(&mut event.what, name);
        }
        self.let_old_go(|_| true);
        let mut all = mem::take(&mut self.on);
        for on in &mut all {
            if mentions(&on.ready.remembered, name) {
                (on.ready.remembered, on.keeping) = (Value::Null, None);
            }
            on.before = None;
            self.begin_script(on, cx);
        }
        self.on = all;
        cx.notify();
    }

    /// Starts its script, which knows nothing yet, and tells it where the party is.
    fn begin_script(&self, on: &mut On, cx: &App) {
        let news = self.news.clone();
        // When one is on its way already, that one is enough.
        let tell = move || _ = news.try_send(());
        on.stop();
        let (source, clock) = (on.ready.source.clone(), self.clock.clone());
        let past = self.past_before(&on.ready.settings);
        on.script = Some(Script::start_after(past, source, clock, tell));
        (on.knows, on.knows_queue, on.is_end_told) = (Party::default(), false, false);
        self.tell_song(on, true, cx);
        on.catch_up(&self.party, self.at(cx));
    }

    fn at(&self, cx: &App) -> At {
        At {
            at: self.position,
            now: cx.background_executor().now() - self.began,
        }
    }

    /// Tells it the start of the song that is on, if there is one.
    fn tell_song(&self, on: &mut On, is_new_song: bool, cx: &App) {
        let Some(song) = &self.song else {
            return;
        };
        on.width = self.width;
        on.knows.tuning = self.party.tuning;
        if is_new_song {
            (on.line, on.beat, on.knows.is_playing) = (None, None, true);
        }
        let (settings, remembered) = (on.ready.settings.clone(), on.ready.remembered.clone());
        let what = self.start(song, settings, remembered, is_new_song);
        on.tell(self.at(cx), what);
    }

    /// The number of the last song.
    fn number(&self) -> u32 {
        self.songs.saturating_sub(1)
    }

    /// The screen has another shape now.
    fn tell_shape(&mut self, cx: &App) {
        let mut all = mem::take(&mut self.on);
        for on in &mut all {
            self.tell_song(on, false, cx);
        }
        self.on = all;
    }

    /// Why this one is stopped. With the next song it is well again.
    pub fn why_stopped(&self, hash: &str) -> Option<Miss> {
        let on = self.on.iter().find(|on| on.ready.hash == hash)?;
        on.script.as_ref()?.end()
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

    #[cfg(test)]
    pub fn leaving(&self) -> usize {
        self.leaving.len()
    }

    /// How many are stopped until the next song.
    pub fn stopped(&self) -> usize {
        let scripts = self.on.iter().filter_map(|on| on.script.as_ref());
        scripts.filter(|script| script.end().is_some()).count()
    }

    /// One that was stopped begins again with this song.
    pub fn begin_song(&mut self, song: Song, tuning: Tuning, cx: &mut Context<Self>) {
        // When one song takes the place of another, nobody says that the first one is over.
        self.end_song(None, cx);
        (self.party.tuning, self.party.is_playing) = (tuning, true);
        self.song = Some(song);
        self.songs += 1;
        // Until the stage shows it, nobody has seen another place in it.
        self.position = Duration::ZERO;
        self.keep_start(cx);
        self.let_old_go(|_| true);
        let mut all = mem::take(&mut self.on);
        for on in &mut all {
            on.before = None;
            if on.script.as_ref().is_some_and(|it| it.end().is_some()) {
                self.begin_script(on, cx);
            } else {
                self.tell_song(on, true, cx);
            }
        }
        self.on = all;
        self.look.begin_song();
        cx.notify();
    }

    /// A script that is changed later gets this with what the one that is on remembers now.
    fn keep_start(&mut self, cx: &App) {
        let remembered = self.on.first().map(|on| on.ready.remembered.clone());
        let start = self
            .song
            .as_ref()
            .map(|song| self.start(song, Map::new(), remembered.unwrap_or_default(), true));
        start
            .into_iter()
            .for_each(|start| self.keep_past(start, cx));
    }

    /// Lets go of the ones that were changed. What the guard shows of one is still drawn.
    fn let_old_go(&mut self, may_go: impl Fn(&On) -> bool) {
        let all = self.on.iter_mut().filter(|on| may_go(on));
        let old = all.filter_map(|on| on.old.take());
        let shown = &self.look.shown().layers;
        let old = old.flat_map(|old| old.with_old());
        self.leaving.extend(old.filter(|old| old.is_in(shown)));
    }

    /// Somebody deleted the name of who sings. The scripts hear the song without it when they [begin anew](Self::forget_name).
    pub fn forget_singer(&mut self) {
        if let Some(song) = &mut self.song {
            song.singer.clear();
        }
    }

    /// The song is over, with this score when it has one. It is told once.
    pub fn end_song(&mut self, points: Option<u8>, cx: &App) {
        if self.song.take().is_some() {
            let number = self.number();
            let end = What::End { points, number };
            self.tell_all(&end, cx);
            self.keep_past(end, cx);
        }
    }

    fn tell_all(&self, what: &What, cx: &App) {
        let at = self.at(cx);
        for on in &self.on {
            on.tell(at, what.clone());
        }
    }

    /// How the song is played now, and whether it goes on.
    pub fn set_playing(&mut self, tuning: Tuning, is_playing: bool, cx: &App) {
        if self.song.is_some() {
            (self.party.tuning, self.party.is_playing) = (tuning, is_playing);
            self.tell_party(cx);
        }
    }

    /// The first songs that wait, and how many there are.
    pub fn set_queue(&mut self, first: Vec<Queued>, count: usize, cx: &App) {
        self.party.queue = (first.into(), count);
        self.tell_party(cx);
    }

    fn tell_party(&mut self, cx: &App) {
        let at = self.at(cx);
        for on in &mut self.on {
            on.catch_up(&self.party, at);
        }
    }

    /// Somebody pressed one of the keys that are free for them.
    pub fn press(&self, key: FreeKey, cx: &App) {
        let at = self.at(cx);
        for on in self.on.iter().filter(|on| on.keys.contains(&key)) {
            on.tell(at, What::Key { key: key.name() });
        }
    }

    /// What a microphone hears, for those that may know it.
    pub fn hear_voice(&mut self, loud: f32, high: Option<f32>, cx: &App) {
        let now = cx.background_executor().now();
        if self.voice_at.is_some_and(|last| now - last < VOICE_PAUSE) {
            return;
        }
        self.voice_at = Some(now);
        let at = self.at(cx);
        for on in self.on.iter().filter(|on| on.ready.allowed.voice) {
            on.tell(at, What::Voice { loud, high });
        }
    }

    pub fn set_allowed(&mut self, hash: &str, allowed: Allowed) {
        if let Some(on) = self.on.iter_mut().find(|on| on.ready.hash == hash) {
            on.ready.allowed = allowed;
            if let Some(script) = on.script.as_ref().filter(|_| !allowed.phones) {
                script.leave_guests_out();
            }
        }
    }

    /// What guests have on their phones now: for each script that may and wants to, its number, its name and that. No number is
    /// ever used again for another one.
    pub fn on_phones(&self) -> impl Iterator<Item = (usize, &Line, &OnPhones)> {
        let on = self.on.iter().filter(|on| on.has_phones());
        on.map(|on| (on.owner, &on.ready.name, &on.phones))
    }

    /// A guest sent this to the one with this number. Gives `false` when it does not hear it.
    pub fn hear_guest(&self, owner: usize, what: What, cx: &App) -> bool {
        let mut on = self.on.iter().filter(|on| on.has_phones());
        let on = on.find(|on| on.owner == owner);
        on.is_some_and(|on| on.tell(self.at(cx), what))
    }

    /// The answer to a search of this one.
    pub fn give_found(&self, hash: &str, search: String, songs: Vec<Found>, cx: &App) {
        self.tell_one(hash, What::Found { search, songs }, cx);
    }

    /// Something that this one asked for was not done.
    pub fn refuse(&self, hash: &str, act: &'static str, why: Why, cx: &App) {
        self.tell_one(hash, What::Refused { act, why }, cx);
    }

    fn tell_one(&self, hash: &str, what: What, cx: &App) {
        if let Some(on) = self.find(hash) {
            on.tell(self.at(cx), what);
        }
    }

    fn find(&self, hash: &str) -> Option<&On> {
        self.on.iter().find(|on| on.ready.hash == hash)
    }

    pub fn name(&self, hash: &str) -> Option<Line> {
        self.find(hash).map(|on| on.ready.name.clone())
    }

    /// The sound of this one in this place.
    pub fn sound(&self, hash: &str, place: usize) -> Option<Arc<Clip>> {
        self.find(hash)?.ready.sounds.get(place).cloned()
    }

    fn wake(&mut self, owner: usize, cx: &App) {
        let at = self.at(cx);
        for on in self.on.iter_mut().filter(|on| on.script_of == owner) {
            on.waking = None;
            on.tell(at, What::Wake);
        }
    }

    fn keep(&mut self, owner: usize, cx: &mut Context<Self>) {
        for on in self.on.iter_mut().filter(|on| on.script_of == owner) {
            on.keeping = None;
            cx.emit(on.remembers());
        }
    }

    /// What this one has to remember, when that still waits to be kept. Nobody else hears of it after this.
    pub fn take_unkept(&mut self, hash: &str) -> Option<Value> {
        let on = self.on.iter_mut().find(|on| on.ready.hash == hash)?;
        drop(on.keeping.take()?);
        Some(on.ready.remembered.clone())
    }

    /// The shape of the screen on which the next song will be.
    pub fn expect_room(&mut self, room: Size<Pixels>) {
        self.width = width_of(room);
    }

    /// Tells the scripts what is new, and takes their pictures. `words` says where the lyrics and what is at the top are when a script puts
    /// the lyrics there. `None` without a script, and then everything is as it always was.
    pub fn follow(
        &mut self,
        seen: &Seen,
        mut words: impl FnMut(&Lyrics) -> [Option<Bounds<Pixels>>; 2],
        cx: &mut App,
    ) -> Option<Frame> {
        self.song.as_ref()?;
        self.position = seen.position;
        self.width = width_of(seen.room);
        let unit = seen.room.height / 100.;
        if self.on.iter().any(|on| on.width != self.width) {
            self.tell_shape(cx);
        }
        let now = self.at(cx).now;
        for on in &mut self.on {
            on.follow(seen, now);
        }
        self.let_old_go(On::has_answered);
        let layers: Vec<_> = self.in_order().filter_map(On::layer).collect();
        let has_background = |layers: &[Layer]| {
            let old = self.on.iter().filter_map(|on| on.old.as_deref());
            let mut all = self.on.iter().chain(old).chain(&self.leaving);
            all.any(|on| on.ready.on == DrawsOn::Background && on.is_in(layers))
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
        let frame = Frame {
            lyrics: shown.lyrics,
            sung,
            rest,
            has_background: has_background(&shown.layers),
            is_held: shown.is_held,
        };
        self.leaving.retain(|on| on.is_in(&shown.layers));
        Some(frame)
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
            let mut all = self.on.iter_mut().chain(&mut self.leaving);
            let Some(on) = all.find_map(|on| on.with_owner(layer.owner)) else {
                // untested: only when all were off and are on again, before the guard lets the last picture go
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

/// For a height of 100.
fn width_of(room: Size<Pixels>) -> f32 {
    room.width / (room.height / 100.)
}

/// Whether this name is anywhere in it, in whichever case.
pub fn mentions(value: &Value, name: &str) -> bool {
    let name = name.to_lowercase();
    let has_it = |text: &str| text.to_lowercase().contains(&name);
    let mut left = vec![value];
    while let Some(value) = left.pop() {
        match value {
            Value::String(text) if has_it(text) => return true,
            Value::Array(list) => left.extend(list),
            Value::Object(object) if object.keys().any(|key| has_it(key)) => return true,
            Value::Object(object) => left.extend(object.values()),
            _ => {}
        }
    }
    false
}

fn area(bounds: Bounds<Pixels>, unit: Pixels) -> Area {
    [
        bounds.left() / unit,
        bounds.top() / unit,
        bounds.right() / unit,
        bounds.bottom() / unit,
    ]
}

/// Does this after some time on the clock of the app, unless the task is dropped before.
fn later(
    after: Duration,
    cx: &Context<Scripts>,
    act: impl FnOnce(&mut Scripts, &mut Context<Scripts>) + 'static,
) -> Task<()> {
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(after).await;
        let _ = this.update(cx, act);
    })
}

fn line_event(line: usize, words: &LyricLine, now: Duration) -> Event {
    let (text, times) = (words.text().to_owned(), pieces(words));
    Event {
        at: words.first_start(),
        now,
        what: What::Line { line, text, times },
    }
}

/// Takes a deleted name out of something that a script will hear again.
fn forget_in(what: &mut What, name: &str) {
    if let What::Start {
        singer, remembered, ..
    } = what
    {
        if mentions(&singer.as_str().into(), name) {
            singer.clear();
        }
        if mentions(remembered, name) {
            *remembered = Value::Null;
        }
    }
}

impl On {
    fn new(owner: usize, ready: Ready) -> Self {
        let looked_at = ready.images.iter().map(|image| image.looked_at.clone());
        Self {
            owner,
            script_of: owner,
            looked_at: looked_at.collect(),
            ready,
            script: None,
            knows: Party::default(),
            knows_queue: false,
            keys: Vec::new(),
            phones: OnPhones::default(),
            waking: None,
            keeping: None,
            before: None,
            old: None,
            width: 0.,
            line: None,
            beat: None,
            is_end_told: false,
            shapes: Shapes::default(),
        }
    }

    /// The same one after somebody changed its package. With the same script, that goes on and only the images are others. What was
    /// seen stays as it was, with its own images: the guard against flashes may still hold it.
    fn changed_to(mut self, mut new: Self) -> Self {
        let picture = self.picture();
        let (old, now) = (&self.ready, &new.ready);
        let goes_on = old.source == now.source && old.on == now.on && old.settings == now.settings;
        let before = self.old.take();
        if goes_on {
            // All that is about the script stays where it is.
            mem::swap(&mut self.owner, &mut new.owner);
            mem::swap(&mut self.looked_at, &mut new.looked_at);
            mem::swap(&mut self.ready, &mut new.ready);
            mem::swap(&mut self.shapes, &mut new.shapes);
        }
        let (mut on, mut seen) = if goes_on { (self, new) } else { (new, self) };
        if picture.is_none() {
            on.old = before;
            return on;
        }
        seen.stop();
        (seen.before, seen.old) = (picture, before);
        on.old = Some(Box::new(seen));
        on
    }

    /// This one and all that were there before it.
    fn with_old(mut self) -> Vec<Self> {
        let old = self.old.take().map(|old| old.with_old());
        let mut all = old.unwrap_or_default();
        all.push(self);
        all
    }

    fn with_owner(&mut self, owner: usize) -> Option<&mut Self> {
        if self.owner == owner {
            return Some(self);
        }
        self.old.as_deref_mut()?.with_owner(owner)
    }

    /// Also without a picture, or when it was stopped.
    fn has_answered(&self) -> bool {
        self.script.as_ref().is_some_and(Script::is_idle) || self.own_picture().is_some()
    }

    /// What others still have to do for it when it goes.
    fn say_goodbye(&mut self, cx: &mut Context<Scripts>) {
        if self.keeping.take().is_some() {
            cx.emit(self.remembers());
        }
        cx.emit(ScriptsEvent::Left {
            sounds: self.ready.sounds.clone(),
        });
    }

    fn is_in(&self, layers: &[Layer]) -> bool {
        layers.iter().any(|layer| layer.owner == self.owner)
    }

    /// Nothing that it asked for before counts any more, but what it has to remember.
    fn stop(&mut self) {
        (self.script, self.waking) = (None, None);
        self.keys.clear();
        self.phones = OnPhones::default();
    }

    /// One that was stopped hears nothing, so nobody can send it something.
    fn has_phones(&self) -> bool {
        let is_at_work = self.script.as_ref().is_some_and(|it| it.end().is_none());
        self.ready.allowed.phones && is_at_work && !self.phones.is_empty()
    }

    /// Gives `false` when it will not hear this.
    fn tell(&self, At { at, now }: At, what: What) -> bool {
        // One that is off is not among those that hear something.
        let script = self.script.as_ref();
        script.is_some_and(|script| script.tell(Event { at, now, what }))
    }

    /// Tells it what is not as it knows it.
    fn catch_up(&mut self, party: &Party, at: At) {
        let before = mem::replace(&mut self.knows, party.clone());
        if before.tuning != party.tuning {
            self.tell(at, What::Tune(party.tuning));
        }
        if before.is_playing != party.is_playing {
            let what = if party.is_playing {
                What::Play
            } else {
                What::Pause
            };
            self.tell(at, what);
        }
        let knew_queue = mem::replace(&mut self.knows_queue, true);
        if !knew_queue || before.queue != party.queue {
            let (songs, count) = &party.queue;
            let songs = songs.iter().map(|song| self.waiting(song)).collect();
            let count = *count;
            self.tell(at, What::Queue { songs, count });
        }
    }

    fn waiting(&self, song: &Queued) -> Waiting {
        Waiting {
            id: song.id,
            title: song.title.clone(),
            artist: song.artist.clone(),
            singer: song.singer.clone(),
            own: song.by.as_ref() == Some(&self.ready.hash),
        }
    }

    fn remembers(&self) -> ScriptsEvent {
        ScriptsEvent::Remembers {
            hash: self.ready.hash.clone(),
            value: self.ready.remembered.clone(),
        }
    }

    /// Takes what its script has asked for since the last time.
    fn take_asks(&mut self, cx: &mut Context<Scripts>) {
        let Some(script) = &self.script else {
            // untested: one that is off is not among those that are asked
            return;
        };
        let (asks, owner) = (script.take_asks(), self.script_of);
        self.keys = asks.keys.unwrap_or_else(|| mem::take(&mut self.keys));
        self.phones = asks.phones.unwrap_or_else(|| mem::take(&mut self.phones));
        if let Some(after) = asks.wake {
            self.waking = Some(later(after, cx, move |this, cx| this.wake(owner, cx)));
        }
        if let Some(value) = asks.remember.filter(|new| *new != self.ready.remembered) {
            self.ready.remembered = value;
            let keep = || later(KEEP_AFTER, cx, move |this, cx| this.keep(owner, cx));
            self.keeping.get_or_insert_with(keep);
        }
        if !asks.acts.is_empty() {
            cx.emit(ScriptsEvent::Wants {
                hash: self.ready.hash.clone(),
                acts: asks.acts,
            });
        }
    }

    /// Tells it the line and the beat on the stage, when they are other ones.
    fn follow(&mut self, seen: &Seen, now: Duration) {
        // Also when it has answered without a picture, or was stopped.
        if self.script.as_ref().is_some_and(Script::is_idle) {
            self.before = None;
        }
        if let Some((line, words)) = seen.line {
            let known = self.line.as_ref();
            if known.is_none_or(|(known, one)| *known != line || one.text() != words.text()) {
                self.line = Some((line, words.clone()));
                let Event { at, what, .. } = line_event(line, words, now);
                self.tell(At { at, now }, what);
            }
        }
        if let Some(beat) = seen.beat
            && self.beat != Some(beat.start)
        {
            self.beat = Some(beat.start);
            let every = (beat.end - beat.start).max(Duration::from_millis(1));
            let Beat {
                beat, bar, start, ..
            } = beat;
            self.tell(At { at: start, now }, What::Beat { beat, bar, every });
        }
    }

    fn own_picture(&self) -> Option<Arc<Picture>> {
        self.script.as_ref().and_then(Script::picture)
    }

    fn picture(&self) -> Option<Arc<Picture>> {
        self.own_picture().or_else(|| self.before.clone())
    }

    fn layer(&self) -> Option<Layer> {
        let Some(picture) = self.picture() else {
            return self.old.as_ref()?.layer();
        };
        Some(Layer {
            owner: self.owner,
            picture,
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
    fn a_name_is_found_wherever_it_is() {
        use serde_json::json;
        for value in [
            json!("พี่ Nok ร้อง"),
            json!(["a", 1, {"b": [null, "NOK"]}]),
            json!({"a": {"nok": true}}),
        ] {
            assert!(mentions(&value, "Nok"), "{value}");
        }
        for value in [json!(null), json!("No"), json!({"a": ["b", 2, false]})] {
            assert!(!mentions(&value, "Nok"), "{value}");
        }
    }

    #[test]
    fn a_deleted_name_goes_out_of_what_is_told_again() {
        let after = |singer: &str, remembered: Value| {
            let mut what = What::Start {
                width: 160.,
                title: "Nok".to_owned(),
                artist: String::new(),
                length: Duration::ZERO,
                tuning: Tuning::default(),
                number: 0,
                singer: singer.to_owned(),
                settings: Map::new(),
                remembered,
                is_new_song: true,
            };
            forget_in(&mut what, "nok");
            let What::Start {
                singer, remembered, ..
            } = what
            else {
                unreachable!("it stays a start");
            };
            (singer, remembered)
        };
        let best = |name: &str| serde_json::json!({ "best": name });
        assert_eq!(after("Nok", best("Nok")), (String::new(), Value::Null));
        assert_eq!(after("Ann", best("Nok")), ("Ann".to_owned(), Value::Null));
        assert_eq!(after("Nok", best("Ann")), (String::new(), best("Ann")));
    }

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
