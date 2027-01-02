//! The scripts that are on: what they hear, and what is seen of them. docs/architecture.md, Scripts, says how that goes.
//!
//! The window says what happens at the party, and the stage asks once for each frame. Nothing here waits for a script, and nothing
//! that one asks for is done here: `main_window/acts.rs` does that.

use std::{
    hash::{BuildHasher, RandomState},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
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
        self, Act, Area, Clock, Copies, Event, Found, FreeKey, Layer, Load, Look, Lyrics, Miss,
        Moment, Picture, Piece, Rgb, Script, Source, Tuning, Waiting, Wanted, What, Why, Words,
    },
};
use qaraoke_song::{Beat, LyricLine};
use serde_json::{Map, Value};

use crate::{
    background,
    network::{Answer, Network, Reach},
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
    /// Somebody said yes to the microphone.
    pub hears_voice: bool,
    /// Where somebody lets it go on the network.
    pub reach: Reach,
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

struct On {
    /// Never the same for two of them.
    owner: usize,
    ready: Ready,
    looked_at: Arc<[Copies]>,
    /// None after it was turned off.
    script: Option<Script>,
    knows: Party,
    /// It has heard of the queue. That comes first of all without a song, also when nobody waits, so that it can ask for something.
    knows_queue: bool,
    /// The keys that it wants to hear.
    keys: Vec<FreeKey>,
    /// Waits for the time at which it wants to wake.
    waking: Option<Task<()>>,
    /// Waits until what it remembers is kept.
    keeping: Option<Task<()>>,
    /// What it loads from the network, each with a number of its own.
    loads: Vec<(u64, Loading)>,
    /// The last picture of the one before, when it began anew in the middle of a song. It stays until there is another one, or
    /// the stage would be empty for a moment.
    before: Option<Arc<Picture>>,
    /// The shape of the screen in its last start.
    width: f32,
    line: Option<(usize, String)>,
    beat: Option<Duration>,
    /// Somebody was told that it was stopped.
    is_end_told: bool,
    shapes: Shapes,
}

/// Something on its way from the network. When this is dropped, nothing more of it goes out, and nobody hears the answer.
struct Loading {
    address: String,
    is_over: Arc<AtomicBool>,
    _answer: Task<()>,
}

impl Drop for Loading {
    fn drop(&mut self) {
        self.is_over.store(true, Ordering::Relaxed);
    }
}

pub struct Scripts {
    clock: Clock,
    network: Network,
    last_load: u64,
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
            network: Network::default(),
            last_load: 0,
            on: Vec::new(),
            leaving: Vec::new(),
            last_owner: 0,
            song: None,
            songs: 0,
            party: Party::default(),
            width: USUAL_WIDTH,
            voice_at: None,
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
            on.take_asks(cx);
            let end = on.script.as_ref().and_then(Script::end);
            if let Some(end) = end.filter(|_| !on.is_end_told) {
                on.is_end_told = true;
                on.loads.clear();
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
        self.let_go(|on| on.ready.hash == ready.hash, cx);
        self.last_owner += 1;
        let looked_at = ready.images.iter().map(|image| image.looked_at.clone());
        let mut on = On {
            owner: self.last_owner,
            looked_at: looked_at.collect(),
            ready,
            script: None,
            knows: Party::default(),
            knows_queue: false,
            keys: Vec::new(),
            waking: None,
            keeping: None,
            loads: Vec::new(),
            before: None,
            width: 0.,
            line: None,
            beat: None,
            is_end_told: false,
            shapes: Shapes::default(),
        };
        self.begin_script(&mut on, cx);
        self.on.push(on);
        cx.notify();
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
            if on.keeping.take().is_some() {
                cx.emit(on.remembers());
            }
            cx.emit(ScriptsEvent::Left {
                sounds: on.ready.sounds.clone(),
            });
            if on.is_in(&self.look.shown().layers) {
                self.leaving.push(on);
            }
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
        let mut all = std::mem::take(&mut self.on);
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
        let mut all = std::mem::take(&mut self.on);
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
        on.script = Some(Script::start(
            on.ready.source.clone(),
            self.clock.clone(),
            tell,
        ));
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
        let what = What::Start {
            width: self.width,
            title: song.title.clone(),
            artist: song.artist.clone(),
            length: song.length,
            tuning: self.party.tuning,
            number: self.number(),
            singer: song.singer.clone(),
            settings: on.ready.settings.clone(),
            remembered: on.ready.remembered.clone(),
            is_new_song,
        };
        on.tell(self.at(cx), what);
    }

    /// The number of the last song.
    fn number(&self) -> u32 {
        self.songs.saturating_sub(1)
    }

    /// The screen has another shape now.
    fn tell_shape(&mut self, cx: &App) {
        let mut all = std::mem::take(&mut self.on);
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
        let mut all = std::mem::take(&mut self.on);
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
            self.tell_all(&What::End { points, number }, cx);
        }
    }

    fn tell_all(&self, what: &What, cx: &App) {
        let at = self.at(cx);
        self.on.iter().for_each(|on| on.tell(at, what.clone()));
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
        for on in self.on.iter().filter(|on| on.ready.hears_voice) {
            on.tell(at, What::Voice { loud, high });
        }
    }

    /// What somebody lets this one use from now on. When it may go to one place less, all that is on its way is stopped: a server
    /// could still send any of it on to there.
    pub fn set_allowed(&mut self, hash: &str, hears_voice: bool, reach: Reach, cx: &App) {
        let at = self.at(cx);
        let Some(on) = self.on.iter_mut().find(|on| on.ready.hash == hash) else {
            return;
        };
        on.ready.hears_voice = hears_voice;
        let before = std::mem::replace(&mut on.ready.reach, reach);
        if !on.ready.reach.covers(&before) {
            for (_, loading) in std::mem::take(&mut on.loads) {
                on.tell(at, refused_load(&loading.address, Why::Place));
            }
        }
    }

    /// Loads something for this one, on a thread of its own, so that nothing waits for it. `may_go_on` is asked whenever a server
    /// sends the request on.
    pub fn load(
        &mut self,
        hash: &str,
        load: &Load,
        may_go_on: impl FnMut() -> bool + Send + 'static,
        cx: &mut Context<Self>,
    ) -> Result<(), Why> {
        let is_one = |on: &&mut On| on.ready.hash == hash && !on.is_end_told;
        let on = self.on.iter_mut().find(is_one).ok_or(Why::Place)?;
        self.last_load += 1;
        let (owner, number) = (on.owner, self.last_load);
        let is_over = Arc::new(AtomicBool::new(false));
        let (send, answer) = async_channel::bounded(1);
        let (network, asked) = (self.network.clone(), load.clone());
        let (reach, ends) = (on.ready.reach.clone(), is_over.clone());
        let work = move || send.try_send(network.load(&asked, &reach, ends, may_go_on));
        let thread = thread::Builder::new().name("network".to_owned());
        // untested: only a computer without room for a thread has an error here
        thread.spawn(work).map_err(|_| Why::Failed)?;
        let answer = cx.spawn(async move |this, cx| {
            // untested: without an answer the thread has ended by itself, which it never does
            let answer = answer.recv().await.unwrap_or(Err(Why::Failed));
            let _ = this.update(cx, |this, cx| this.give_loaded(owner, number, answer, cx));
        });
        let loading = Loading {
            address: load.address.clone(),
            is_over,
            _answer: answer,
        };
        on.loads.push((number, loading));
        Ok(())
    }

    fn give_loaded(
        &mut self,
        owner: usize,
        number: u64,
        answer: Result<Answer, Why>,
        cx: &mut Context<Self>,
    ) {
        let at = self.at(cx);
        for on in self.on.iter_mut().filter(|on| on.owner == owner) {
            // One that is stopped meanwhile has dropped its loads, and this task with them.
            let Some(place) = on.loads.iter().position(|(one, _)| *one == number) else {
                // untested: see above
                continue;
            };
            let (_, loading) = on.loads.remove(place);
            let load = loading.address.clone();
            let what = match &answer {
                Ok(Answer { status, text }) => What::Loaded {
                    load,
                    status: *status,
                    text: text.clone(),
                },
                Err(why) => refused_load(&load, *why),
            };
            on.tell(at, what);
        }
    }

    #[cfg(test)]
    pub fn set_network(&mut self, network: Network) {
        self.network = network;
    }

    /// The answer to a search of this one.
    pub fn give_found(&self, hash: &str, search: String, songs: Vec<Found>, cx: &App) {
        self.tell_one(hash, What::Found { search, songs }, cx);
    }

    /// Something that this one asked for was not done.
    pub fn refuse(&self, hash: &str, act: &Act, why: Why, cx: &App) {
        let what = match act {
            Act::Load(load) => refused_load(&load.address, why),
            _ => What::Refused {
                act: act.name(),
                why,
                load: None,
            },
        };
        self.tell_one(hash, what, cx);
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
        for on in self.on.iter_mut().filter(|on| on.owner == owner) {
            on.waking = None;
            on.tell(at, What::Wake);
        }
    }

    fn keep(&mut self, owner: usize, cx: &mut Context<Self>) {
        for on in self.on.iter_mut().filter(|on| on.owner == owner) {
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
        let layers: Vec<_> = self.in_order().filter_map(On::layer).collect();
        let has_background = |layers: &[Layer]| {
            let mut all = self.on.iter().chain(&self.leaving);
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
            let Some(on) = all.find(|on| on.owner == layer.owner) else {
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

fn refused_load(address: &str, why: Why) -> What {
    What::Refused {
        act: "load",
        why,
        load: Some(address.to_owned()),
    }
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

/// The characters of a line that are sung at the same time, each with that.
fn pieces(line: &LyricLine) -> Vec<Piece> {
    let of_one_time = line
        .characters()
        .chunk_by(|one, next| one.start == next.start);
    let pieces = of_one_time.filter_map(|piece| {
        let (first, last) = (piece.first()?, piece.last()?);
        let text = &line.text()[first.bytes.start..last.bytes.end];
        Some(Piece(first.start, text.to_owned()))
    });
    pieces.collect()
}

impl On {
    fn is_in(&self, layers: &[Layer]) -> bool {
        layers.iter().any(|layer| layer.owner == self.owner)
    }

    /// Nothing that it asked for before counts any more, but what it has to remember.
    fn stop(&mut self) {
        (self.script, self.waking) = (None, None);
        self.keys.clear();
        self.loads.clear();
    }

    fn tell(&self, At { at, now }: At, what: What) {
        let Some(script) = &self.script else {
            // untested: one that is off is not among those that hear something
            return;
        };
        script.tell(Event { at, now, what });
    }

    /// Tells it what is not as it knows it.
    fn catch_up(&mut self, party: &Party, at: At) {
        let before = std::mem::replace(&mut self.knows, party.clone());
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
        let knew_queue = std::mem::replace(&mut self.knows_queue, true);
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
        let (asks, owner) = (script.take_asks(), self.owner);
        self.keys = asks.keys.unwrap_or_else(|| std::mem::take(&mut self.keys));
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
            if known.is_none_or(|(known, text)| *known != line || text != words.text()) {
                let text = words.text().to_owned();
                self.line = Some((line, text.clone()));
                let (at, times) = (words.first_start(), pieces(words));
                self.tell(At { at, now }, What::Line { line, text, times });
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

    fn layer(&self) -> Option<Layer> {
        let picture = self.script.as_ref().and_then(Script::picture);
        Some(Layer {
            owner: self.owner,
            picture: picture.or_else(|| self.before.clone())?,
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
