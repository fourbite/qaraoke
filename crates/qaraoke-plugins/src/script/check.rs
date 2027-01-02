//! Plays a whole song to a script without a window, and measures how far it is from each limit. For the one who makes it.

use std::{
    mem,
    sync::{Arc, atomic::AtomicBool},
    thread,
    time::Duration,
};

use qaraoke_song::{LyricLine, Music};
use serde_json::{Map, Value};

use super::{
    Area, Asks, Clock, Copies, Event, FreeKey, Layer, Look, Lyrics, Mistake, Moment, OnPhones,
    Picture, Rgb, Screen, Source, Tuning, Wanted, What, Words,
    engine::{LONGEST_ANSWER, MOST_MEMORY},
    event::pieces,
    picture::Load,
    reading::{MOST, MOST_PARTS},
    running::{Heard, Missed, Running},
    small::MOST_COVERED,
    words::{Unknown, unknown},
};

/// The screens that it is tried on: a television, a laptop that is higher, and a wide one. The whole song goes over the first.
const WIDTHS: [f32; 3] = [1600. / 9., 160., 2100. / 9.];
/// The lines of a television.
const LINES: f32 = 1080.;
/// Two looks at the picture are so far apart. Frames that come slower say that the computer is slow.
const FRAME: Duration = Duration::from_millis(33);
/// The guard looks at other points each time the app starts. These stand for all of them.
const SEEDS: [u64; 3] = [1, 2, 3];

pub const KB: f32 = 1024.;
pub const MB: f32 = KB * KB;

/// What is played.
pub struct Song {
    pub title: String,
    pub lyrics: Vec<LyricLine>,
    pub music: Music,
}

/// What is checked.
pub struct Checked {
    pub source: Source,
    pub images: Arc<[Copies]>,
    /// It has the stage, so it says where the lyrics are.
    pub has_lyrics: bool,
    pub settings: Map<String, Value>,
    /// The light that the texts of the app bear behind them, and the colour of the empty stage.
    pub bearable: f32,
    pub below: Rgb,
}

/// Something that has a limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// The slowest answer to a start, in milliseconds.
    Start,
    /// The slowest other one.
    Answer,
    Parts,
    Shapes,
    Points,
    Letters,
    /// In screens.
    Covered,
    /// In KB.
    AnswerSize,
    /// In MB, with the engine.
    Memory,
    /// Of the package: how many files, and how large it is as a file and unpacked, in MB.
    Files,
    Packed,
    Unpacked,
    /// In KB.
    Script,
    /// The images for the script: how many, and their pixels in millions.
    Images,
    Pixels,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Used {
    pub limit: Limit,
    pub used: f32,
    pub most: f32,
}

impl Used {
    pub fn new(limit: Limit, used: f32, most: f32) -> Self {
        Self { limit, used, most }
    }

    pub fn fits(&self) -> bool {
        self.used <= self.most
    }
}

#[derive(Debug, PartialEq)]
pub struct Measured {
    pub used: Vec<Used>,
    /// When the app would hold a picture back, because it would flash, each with a second between them at least.
    pub held: Vec<Duration>,
    /// How dark the app has to make the place behind the words, from 0 to 1. That is allowed, and seldom looks good.
    pub shade: f32,
    pub unknown: Vec<Unknown>,
}

impl Measured {
    pub fn fits(&self) -> bool {
        self.held.is_empty() && self.used.iter().all(Used::fits)
    }
}

/// What went wrong, and at which event.
#[derive(Debug, PartialEq)]
pub struct Failed {
    pub mistake: Mistake,
    /// `None` while it was loaded.
    pub at: Option<Box<Event>>,
}

/// Ends at the first answer that the app would not take.
pub fn check(checked: &Checked, song: &Song, clock: &Clock) -> Result<Measured, Failed> {
    let is_over = AtomicBool::new(false);
    let running = Running::new(&checked.source, clock, &is_over);
    let running = running.map_err(|(mistake, _)| Failed { mistake, at: None })?;
    let mut check = Check::new(checked, running);
    for width in WIDTHS.into_iter().skip(1) {
        // Only the start draws for another width, and the first beats.
        let events = events(song, checked, width).into_iter().take(FIRST);
        events.into_iter().try_for_each(|event| check.hear(event))?;
        check.began += song.music.duration();
    }
    check.play(song, events(song, checked, WIDTHS[0]))?;
    Ok(check.end())
}

/// So many events of a song show what another width does.
const FIRST: usize = 20;

/// All that a script hears in this song when nobody touches anything, in the order of their times.
fn events(song: &Song, checked: &Checked, width: f32) -> Vec<Happens> {
    let start = What::Start {
        width,
        title: song.title.clone(),
        artist: String::new(),
        length: song.music.duration(),
        tuning: Tuning::default(),
        number: 0,
        singer: String::new(),
        settings: checked.settings.clone(),
        remembered: Value::Null,
        is_new_song: true,
    };
    let nobody_waits = What::Queue {
        songs: Vec::new(),
        count: 0,
    };
    let lines = song.lyrics.iter().enumerate().map(|(line, lyrics)| {
        let what = What::Line {
            line,
            text: lyrics.text().to_owned(),
            times: pieces(lyrics),
        };
        (lyrics.first_start(), what)
    });
    let mut events: Vec<_> = lines.chain(beats(&song.music)).collect();
    events.sort_by_key(|(at, _)| *at);
    let end = What::End {
        points: Some(100),
        number: 0,
    };
    events.splice(
        0..0,
        [start, nobody_waits].map(|what| (Duration::ZERO, what)),
    );
    events.push((song.music.duration(), end));
    events
}

/// Something at its place in the song.
type Happens = (Duration, What);

fn beats(music: &Music) -> Vec<Happens> {
    let mut beats: Vec<Happens> = Vec::new();
    let mut at = Duration::ZERO;
    while at < music.duration() {
        let beat = music.beat_at(at);
        let what = What::Beat {
            beat: beat.beat,
            bar: beat.bar,
            every: beat.end - beat.start,
        };
        beats.push((beat.start, what));
        at = beat.end.max(at + Duration::from_millis(1));
    }
    // The end of a beat can be a moment too early for the next one.
    beats.dedup_by_key(|(at, _)| *at);
    beats
}

/// Two keys are pressed so far apart, and so are two buttons on phones. Nobody is quicker for long, and then nothing large may
/// flash.
const KEY_PAUSE: Duration = Duration::from_secs(1);

/// The longest name and the longest text that a guest can send, in characters. `qaraoke-remote` takes no longer ones.
const GUEST: usize = 40;
const WRITTEN: usize = 80;

/// What the script waits for besides the song. It gets each of its keys and all that guests can send once, and its time each time.
#[derive(Default)]
struct WaitsFor {
    keys: Vec<FreeKey>,
    phones: OnPhones,
    pressed: Vec<What>,
    next_key: Duration,
    wake: Option<Duration>,
}

impl WaitsFor {
    fn take(&mut self, asks: Asks, at: Duration) {
        self.keys = asks.keys.unwrap_or_else(|| mem::take(&mut self.keys));
        self.phones = asks.phones.unwrap_or_else(|| mem::take(&mut self.phones));
        self.wake = asks.wake.map(|after| at + after).or(self.wake);
    }

    /// What of it has come by now.
    fn next(&mut self, at: Duration) -> Option<What> {
        if self.wake.take_if(|wake| *wake <= at).is_some() {
            return Some(What::Wake);
        }
        let mut left = self.all().filter(|what| !self.pressed.contains(what));
        let what = left.next().filter(|_| self.next_key <= at)?;
        drop(left);
        self.pressed.push(what.clone());
        self.next_key = at + KEY_PAUSE;
        Some(what)
    }

    /// Each of its keys, each button on the phones, and the longest text.
    fn all(&self) -> impl Iterator<Item = What> {
        let keys = self.keys.iter().map(|key| What::Key { key: key.name() });
        let from_guest = |button: &str, text: String| What::Phone {
            button: button.to_owned(),
            text,
            name: "ก".repeat(GUEST),
        };
        let buttons = self.phones.buttons.iter();
        let buttons = buttons.map(move |button| from_guest(button, String::new()));
        let text = self
            .phones
            .write
            .then(|| from_guest("", "ก".repeat(WRITTEN)));
        keys.chain(buttons).chain(text)
    }
}

struct Check<'a> {
    checked: &'a Checked,
    running: Running<'a>,
    picture: Arc<Picture>,
    width: f32,
    /// When this song began, on the clock that goes on from one to the next.
    began: Duration,
    waits_for: WaitsFor,
    /// What was there, from when on.
    shown: Vec<(Duration, Arc<Picture>)>,
    used: Vec<Used>,
    unknown: Vec<Unknown>,
}

impl<'a> Check<'a> {
    fn new(checked: &'a Checked, running: Running<'a>) -> Self {
        let most = [
            (Limit::Start, super::START.as_millis() as f32),
            (Limit::Answer, super::ANSWER.as_millis() as f32),
            (Limit::Parts, MOST_PARTS as f32),
            (Limit::Shapes, MOST.shapes as f32),
            (Limit::Points, MOST.points as f32),
            (Limit::Letters, MOST.letters as f32),
            (Limit::Covered, MOST_COVERED),
            (Limit::AnswerSize, LONGEST_ANSWER as f32 / KB),
            (Limit::Memory, MOST_MEMORY as f32 / MB),
        ];
        let used = most.map(|(limit, most)| Used::new(limit, 0., most));
        Self {
            checked,
            running,
            picture: Arc::default(),
            width: WIDTHS[0],
            began: Duration::ZERO,
            waits_for: WaitsFor::default(),
            shown: Vec::new(),
            used: used.into(),
            unknown: Vec::new(),
        }
    }

    /// Writes this down when it is the most so far.
    fn note(&mut self, limit: Limit, used: f32) {
        let known = self.used.iter_mut().filter(|one| one.limit == limit);
        known.for_each(|one| one.used = one.used.max(used));
    }

    fn hear(&mut self, (at, what): Happens) -> Result<(), Failed> {
        if let What::Start { width, .. } = what {
            (self.picture, self.width) = (Arc::default(), width);
            self.waits_for = WaitsFor::default();
        }
        let now = self.began + at;
        let event = Event { at, now, what };
        let heard = self.running.hear(&event, &self.picture);
        let heard = heard.map_err(|(mistake, _): Missed| Failed {
            mistake,
            at: Some(event.into()),
        })?;
        self.measure(heard, at);
        Ok(())
    }

    fn measure(&mut self, heard: Heard, at: Duration) {
        let is_start = heard.allowed == super::START;
        let limit = if is_start {
            Limit::Start
        } else {
            Limit::Answer
        };
        self.note(limit, heard.worked.as_secs_f32() * 1000.);
        self.note(Limit::AnswerSize, self.running.size_of_answer() as f32 / KB);
        self.note(Limit::Memory, self.running.memory() as f32 / MB);
        for new in heard.answer.iter().flat_map(unknown) {
            if !self.unknown.contains(&new) {
                self.unknown.push(new);
            }
        }
        if let Some((picture, asks)) = heard.taken {
            self.waits_for.take(asks, at);
            let Load {
                shapes,
                points,
                letters,
            } = picture.load();
            self.note(Limit::Parts, picture.parts.len() as f32);
            self.note(Limit::Shapes, shapes as f32);
            self.note(Limit::Points, points as f32);
            self.note(Limit::Letters, letters as f32);
            self.picture = picture.into();
        }
    }

    /// Goes through the song as the app does, and keeps what is shown.
    fn play(&mut self, song: &Song, events: Vec<Happens>) -> Result<(), Failed> {
        let mut events = events.into_iter().peekable();
        for at in frames(song.music.duration()) {
            while let Some(event) = events.next_if(|(start, _)| *start <= at) {
                self.hear(event)?;
            }
            if let Some(what) = self.waits_for.next(at) {
                self.hear((at, what))?;
            }
            self.shown.push((at, self.picture.clone()));
            self.measure_screen(at);
        }
        // The points come when the song is over.
        events.try_for_each(|event| self.hear(event))
    }

    fn measure_screen(&mut self, at: Duration) {
        let screen = screen(self.width);
        let shapes = self.picture.at(moment(at));
        let covered = shapes.iter().filter_map(|shape| shape.outline(&screen));
        let covered = covered.map(|outline| outline.cost(&screen)).sum();
        self.note(Limit::Covered, covered);
    }

    /// Looks at the whole song with other points at the same time, because that takes longer than all the rest.
    fn end(self) -> Measured {
        let look = |seed| look_through(self.checked, self.width, &self.shown, seed);
        let seen: Vec<_> = thread::scope(|scope| {
            let looks = SEEDS.map(|seed| scope.spawn(move || look(seed)));
            let seen = looks.into_iter().filter_map(|look| look.join().ok());
            seen.collect()
        });
        let shade = seen.iter().map(|(_, shade)| *shade).fold(0., f32::max);
        let held = seen.into_iter().flat_map(|(held, _)| held);
        let mut held: Vec<_> = held.collect();
        held.sort_unstable();
        held.dedup_by(|next, last| *next - *last <= HELD);
        Measured {
            used: self.used,
            held,
            shade,
            unknown: self.unknown,
        }
    }
}

fn frames(length: Duration) -> impl Iterator<Item = Duration> {
    let count = length.as_millis() / FRAME.as_millis();
    (0..=count as u32).map(|number| FRAME * number)
}

fn moment(at: Duration) -> Moment {
    Moment {
        at,
        is_still: false,
    }
}

fn screen(width: f32) -> Screen {
    Screen::new(width * LINES / 100., LINES)
}

/// When something would be held back, for a guard that looks at these points, and how dark it gets behind the words.
fn look_through(
    checked: &Checked,
    width: f32,
    shown: &[(Duration, Arc<Picture>)],
    seed: u64,
) -> (Vec<Duration>, f32) {
    let mut look = Look::new(seed);
    let mut shade: f32 = 0.;
    // What was there the last time, when it can be the same again.
    let mut still = None;
    let is_held = |(at, picture): &&(Duration, Arc<Picture>)| {
        let now = Some((Arc::as_ptr(picture), has_title(*at)));
        // Nothing of it moves, so there is nothing new to see.
        if still == now {
            return false;
        }
        let layer = Layer {
            owner: 0,
            picture: picture.clone(),
            images: checked.images.clone(),
            has_lyrics: checked.has_lyrics,
        };
        let wanted = Wanted {
            layers: vec![layer],
            moment: moment(*at),
            // Nobody is slow here, however far apart two looks are.
            is_moving: false,
            screen: screen(width),
            below: checked.below,
        };
        let words = |lyrics: &Lyrics| words(lyrics, width, *at);
        let shown = look.follow(wanted, words, checked.bearable, *at);
        shade = shade.max(shown.shaded[0].1);
        let is_held = shown.is_held;
        still = now.filter(|_| !is_held && !picture.moves());
        is_held
    };
    let held = shown.iter().filter(is_held).map(|(at, _)| *at).collect();
    (held, shade)
}

/// What is held back within this time after another one is the same flash for a person.
const HELD: Duration = Duration::from_secs(1);

/// How far the words go up and down from the middle of the current line, for one unit of their size: two lines of a song with
/// short ones, which the stage shows as large as it can.
pub const WORDS: [f32; 2] = [15., 39.];

/// How long the title shows.
const TITLE: Duration = Duration::from_secs(5);

fn has_title(at: Duration) -> bool {
    (Duration::ZERO..TITLE).contains(&at)
}

/// About where the stage has the lyrics, and the title in the first seconds.
fn words(lyrics: &Lyrics, width: f32, at: Duration) -> Words {
    let middle = |from: f32, to: f32| -> Area { [width * 0.1, from, width * 0.9, to] };
    let [up, down] = WORDS.map(|far| far * lyrics.size);
    Words {
        lyrics: Some(middle(lyrics.y - up, lyrics.y + down)),
        top: has_title(at).then(|| middle(0., 21.)),
    }
}
