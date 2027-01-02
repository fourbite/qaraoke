//! Plays a whole song to a script without a window, and measures how far it is from each limit. For the one who makes it.

use std::{
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

use qaraoke_song::{LyricLine, Music};
use serde_json::{Map, Value};

use super::{
    Area, Clock, Copies, Event, Layer, Look, Lyrics, Mistake, Moment, Picture, Rgb, Screen, Source,
    Wanted, What, Words,
    engine::{LONGEST_ANSWER, MOST_MEMORY},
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
    }
    check.play(song, events(song, checked, WIDTHS[0]))?;
    Ok(check.end())
}

/// So many events of a song show what another width does.
const FIRST: usize = 20;

/// All that a script hears in this song, in the order of their times.
fn events(song: &Song, checked: &Checked, width: f32) -> Vec<Event> {
    let start = What::Start {
        width,
        title: song.title.clone(),
        number: 0,
        singer: String::new(),
        settings: checked.settings.clone(),
        is_new_song: true,
    };
    let lines = song.lyrics.iter().enumerate().map(|(line, lyrics)| Event {
        at: lyrics.first_start(),
        what: What::Line {
            line,
            text: lyrics.text().to_owned(),
        },
    });
    let mut events: Vec<_> = lines.chain(beats(&song.music)).collect();
    events.sort_by_key(|event| event.at);
    let first = Event {
        at: Duration::ZERO,
        what: start,
    };
    let last = Event {
        at: song.music.duration(),
        what: What::Points {
            points: 100,
            number: 0,
        },
    };
    events.insert(0, first);
    events.push(last);
    events
}

fn beats(music: &Music) -> Vec<Event> {
    let mut beats: Vec<Event> = Vec::new();
    let mut at = Duration::ZERO;
    while at < music.duration() {
        let beat = music.beat_at(at);
        // The end of a beat can be a moment too early for the next one.
        if beats.last().is_none_or(|last| last.at < beat.start) {
            let what = What::Beat {
                beat: beat.beat,
                bar: beat.bar,
                every: beat.end - beat.start,
            };
            beats.push(Event {
                at: beat.start,
                what,
            });
        }
        at = beat.end.max(at + Duration::from_millis(1));
    }
    beats
}

struct Check<'a> {
    checked: &'a Checked,
    running: Running<'a>,
    picture: Picture,
    width: f32,
    looks: [Look; SEEDS.len()],
    used: Vec<Used>,
    held: Vec<Duration>,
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
            picture: Picture::default(),
            width: WIDTHS[0],
            looks: SEEDS.map(Look::new),
            used: used.into(),
            held: Vec::new(),
            unknown: Vec::new(),
        }
    }

    /// Writes this down when it is the most so far.
    fn note(&mut self, limit: Limit, used: f32) {
        let known = self.used.iter_mut().filter(|one| one.limit == limit);
        known.for_each(|one| one.used = one.used.max(used));
    }

    fn hear(&mut self, event: Event) -> Result<(), Failed> {
        if let What::Start { width, .. } = event.what {
            (self.picture, self.width) = (Picture::default(), width);
        }
        let heard = self.running.hear(&event, &self.picture);
        let heard = heard.map_err(|(mistake, _): Missed| Failed {
            mistake,
            at: Some(event.into()),
        })?;
        self.measure(heard);
        Ok(())
    }

    fn measure(&mut self, heard: Heard) {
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
        if let Some(picture) = heard.picture {
            let Load {
                shapes,
                points,
                letters,
            } = picture.load();
            self.note(Limit::Parts, picture.parts.len() as f32);
            self.note(Limit::Shapes, shapes as f32);
            self.note(Limit::Points, points as f32);
            self.note(Limit::Letters, letters as f32);
            self.picture = picture;
        }
    }

    /// Goes through the song as the app does, and looks at the picture all the time.
    fn play(&mut self, song: &Song, events: Vec<Event>) -> Result<(), Failed> {
        let mut events = events.into_iter().peekable();
        let mut at = Duration::ZERO;
        while at <= song.music.duration() {
            while let Some(event) = events.next_if(|event| event.at <= at) {
                self.hear(event)?;
            }
            self.look(at);
            at += FRAME;
        }
        // The points come when the song is over.
        events.try_for_each(|event| self.hear(event))
    }

    fn look(&mut self, at: Duration) {
        let screen = Screen::new(self.width * LINES / 100., LINES);
        let moment = Moment {
            at,
            is_still: false,
        };
        let covered = self.picture.at(moment);
        let covered = covered.iter().filter_map(|shape| shape.outline(&screen));
        let covered: f32 = covered.map(|outline| outline.cost(&screen)).sum();
        self.note(Limit::Covered, covered);
        let layer = Layer {
            owner: 0,
            picture: self.picture.clone().into(),
            images: self.checked.images.clone(),
            has_lyrics: self.checked.has_lyrics,
        };
        let wanted = Wanted {
            layers: vec![layer],
            moment,
            is_moving: true,
            screen,
            below: self.checked.below,
        };
        let (width, bearable) = (self.width, self.checked.bearable);
        let words = |lyrics: &Lyrics| words(lyrics, width, at);
        let mut is_held = false;
        for look in &mut self.looks {
            is_held |= look.follow(wanted.clone(), words, bearable, at).is_held;
        }
        let is_new = self.held.last().is_none_or(|last| at - *last > HELD);
        if is_held && is_new {
            self.held.push(at);
        }
    }

    fn end(self) -> Measured {
        Measured {
            used: self.used,
            held: self.held,
            unknown: self.unknown,
        }
    }
}

/// What is held back within this time after another one is the same flash for a person.
const HELD: Duration = Duration::from_secs(1);

/// About where the stage has two lines of the usual size, and the title in the first seconds.
fn words(lyrics: &Lyrics, width: f32, at: Duration) -> Words {
    let middle = |from: f32, to: f32| -> Area { [width * 0.1, from, width * 0.9, to] };
    Words {
        lyrics: Some(middle(
            lyrics.y - 7. * lyrics.size,
            lyrics.y + 18. * lyrics.size,
        )),
        top: (at < Duration::from_secs(5)).then(|| middle(4., 14.)),
    }
}
