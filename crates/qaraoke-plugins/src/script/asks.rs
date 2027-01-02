//! What a script asks for in its answer, besides a picture: to do something at the party, to be woken, to hear a key, and to have
//! something remembered. It is checked once, here. Whether the app does it is decided there.

use std::{ops::RangeInclusive, time::Duration};

use serde_json::{Map, Value};

use super::{
    lines::Wrong,
    reading::{line, list, object},
    words::ACTS,
};
use crate::package::{line as plain, shown};

/// In one answer.
pub(super) const MOST_THINGS: usize = 8;
/// What can wait for the app. It does far less than that in a minute, so nobody misses the rest.
const MOST_WAITING: usize = 32;
/// On the phones of guests, and the characters in each.
pub(super) const MOST_BUTTONS: usize = 6;
pub(super) const MOST_ON_BUTTON: usize = 12;
/// As JSON, in bytes.
pub(super) const MOST_REMEMBERED: usize = 64 * 1024;
/// In milliseconds: ten times in a second at most, and up to a day.
pub(super) const WAKES: RangeInclusive<f64> = 100.0..=86_400_000.;
/// In milliseconds. Longer than every song.
const PLACES: RangeInclusive<f64> = 0.0..=1e8;

/// The keys that are free for plugins: `F1` to `F8`. They are the same with every layout, and the app uses none of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FreeKey(u8);

impl FreeKey {
    const COUNT: u8 = 8;

    /// By its name, such as `F1`, in whichever case.
    pub fn named(name: &str) -> Option<Self> {
        let all = (1..=Self::COUNT).map(Self);
        let mut all = all.filter(|key| key.name().eq_ignore_ascii_case(name));
        all.next()
    }

    pub fn name(self) -> String {
        format!("F{}", self.0)
    }
}

/// One thing to do. The app cuts a number to what it can do, as it does for a key.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// To look for songs with this text.
    Search(String),
    /// To say this at the top of the stage.
    Say(String),
    /// To play the sound in this place of [`Source::sounds`](super::Source::sounds).
    Sound(usize),
    Queue(QueueAct),
    Song(SongAct),
}

/// For a song that waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueAct {
    /// To put the song with this number at the end. A search gave the number.
    Add(u64),
    /// To move the entry with this id to a place among those that wait, from 0.
    Move {
        id: u64,
        to: usize,
    },
    Remove(u64),
}

/// For the song that is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SongAct {
    /// Or to go on.
    Pause(bool),
    /// To leave it for the next one.
    Next,
    Place(Duration),
    Tune(TuneAct),
}

/// For the way in which that one is played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TuneAct {
    /// In semitones.
    Key(i8),
    /// In percent.
    Speed(u8),
    Guide(bool),
}

impl Act {
    /// As a script writes it.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Search(_) => "search",
            Self::Say(_) => "say",
            Self::Sound(_) => "sound",
            Self::Queue(act) => act.name(),
            Self::Song(act) => act.name(),
        }
    }
}

impl QueueAct {
    fn name(self) -> &'static str {
        match self {
            Self::Add(_) => "add",
            Self::Move { .. } => "move",
            Self::Remove(_) => "remove",
        }
    }
}

impl SongAct {
    fn name(self) -> &'static str {
        match self {
            Self::Pause(_) => "pause",
            Self::Next => "next",
            Self::Place(_) => "place",
            Self::Tune(act) => act.name(),
        }
    }
}

impl TuneAct {
    fn name(self) -> &'static str {
        match self {
            Self::Key(_) => "key",
            Self::Speed(_) => "speed",
            Self::Guide(_) => "guide",
        }
    }
}

/// What guests have of it on their phones, when somebody said yes to that.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OnPhones {
    /// The names of the buttons, each once.
    pub buttons: Vec<String>,
    /// Whether guests can write a text.
    pub write: bool,
}

impl OnPhones {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// All that an answer asks for. What it leaves out stays as it was.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asks {
    pub acts: Vec<Act>,
    /// So much later, on the clock of the app, in the place of the time before.
    pub wake: Option<Duration>,
    /// The only keys that it wants to hear from now on.
    pub keys: Option<Vec<FreeKey>>,
    /// In the place of what guests have now.
    pub phones: Option<OnPhones>,
    pub remember: Option<Value>,
}

impl Asks {
    pub(super) fn read(answer: &Value, sounds: &[String]) -> Result<Self, Wrong> {
        let wake = |wake: &Value| milliseconds(wake, "wake", WAKES);
        Ok(Self {
            acts: read_word(answer, "do", |acts| read_acts(acts, sounds))?.unwrap_or_default(),
            wake: read_word(answer, "wake", wake)?,
            keys: read_word(answer, "keys", read_keys)?,
            phones: read_word(answer, "phones", read_phones)?,
            remember: read_word(answer, "remember", read_remembered)?,
        })
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Leaves out what would happen to another song than the one that it is for.
    pub(super) fn leave_song_alone(&mut self) {
        self.acts.retain(|act| !matches!(act, Act::Song(_)));
    }

    /// Takes in those of a later answer.
    pub(super) fn add(&mut self, later: Self) {
        self.acts.extend(later.acts);
        self.acts.truncate(MOST_WAITING);
        self.wake = later.wake.or(self.wake);
        self.keys = later.keys.or(self.keys.take());
        self.phones = later.phones.or(self.phones.take());
        self.remember = later.remember.or(self.remember.take());
    }
}

/// What the answer has for this word. Something wrong there is likely on a line with it.
fn read_word<T>(
    answer: &Value,
    word: &str,
    read: impl Fn(&Value) -> Result<T, String>,
) -> Result<Option<T>, Wrong> {
    let value = answer.get(word);
    let read = |value| read(value).map_err(|text| Wrong::from(text).near(word, value));
    value.map(read).transpose()
}

fn read_acts(from: &Value, sounds: &[String]) -> Result<Vec<Act>, String> {
    let from = list(from, "do")?;
    if from.len() > MOST_THINGS {
        return Err(format!("there are more than {MOST_THINGS} things to do"));
    }
    let read = |act| read_act(object(act, "a thing to do")?, sounds);
    from.iter().map(read).collect()
}

fn read_act(from: &Map<String, Value>, sounds: &[String]) -> Result<Act, String> {
    let names = || ACTS.iter().map(|act| act.name);
    let mut kinds = names().filter_map(|kind| Some((kind, from.get(kind)?)));
    let (Some((kind, value)), None) = (kinds.next(), kinds.next()) else {
        let names: Vec<_> = names().collect();
        return Err(format!("a thing to do is one of {}", names.join(", ")));
    };
    match kind {
        "search" | "say" | "sound" => read_words(kind, value, sounds),
        "add" | "move" | "remove" => read_for_queue(kind, value, from).map(Act::Queue),
        "pause" | "next" | "place" => read_for_song(kind, value).map(Act::Song),
        _ => read_tune(kind, value).map(|act| Act::Song(SongAct::Tune(act))),
    }
}

fn read_words(kind: &str, value: &Value, sounds: &[String]) -> Result<Act, String> {
    let text = line(value, kind)?;
    match kind {
        "search" => Ok(Act::Search(text.to_owned())),
        "say" => Ok(Act::Say(shown(text))),
        _ => {
            let sound = sounds.iter().position(|sound| sound == text);
            let sound = sound.ok_or_else(|| format!("the package has no sound {text}"))?;
            Ok(Act::Sound(sound))
        }
    }
}

fn read_for_queue(
    kind: &str,
    value: &Value,
    from: &Map<String, Value>,
) -> Result<QueueAct, String> {
    let id = count(value, kind)?;
    match kind {
        "add" => Ok(QueueAct::Add(id)),
        "remove" => Ok(QueueAct::Remove(id)),
        _ => {
            let to = from.get("to").ok_or("a move has no to")?;
            let to = count(to, "to")? as usize;
            Ok(QueueAct::Move { id, to })
        }
    }
}

fn read_for_song(kind: &str, value: &Value) -> Result<SongAct, String> {
    Ok(match kind {
        "pause" => SongAct::Pause(switch(value, kind)?),
        "place" => SongAct::Place(milliseconds(value, kind, PLACES)?),
        _ if switch(value, kind)? => SongAct::Next,
        _ => return Err("next is only true".to_owned()),
    })
}

fn read_tune(kind: &str, value: &Value) -> Result<TuneAct, String> {
    Ok(match kind {
        "key" => TuneAct::Key(number(value, kind, -100.0..=100.)? as i8),
        "speed" => TuneAct::Speed(number(value, kind, 0.0..=255.)? as u8),
        _ => TuneAct::Guide(switch(value, kind)?),
    })
}

fn read_keys(from: &Value) -> Result<Vec<FreeKey>, String> {
    let wrong = || format!("keys are some of F1 to F{}", FreeKey::COUNT);
    let mut keys = Vec::new();
    for key in list(from, "keys")? {
        let key = key.as_str().and_then(FreeKey::named).ok_or_else(wrong)?;
        // So that a long list costs nothing.
        if keys.contains(&key) {
            return Err(wrong());
        }
        keys.push(key);
    }
    Ok(keys)
}

fn read_phones(from: &Value) -> Result<OnPhones, String> {
    let from = object(from, "phones")?;
    let wrong = || format!("a button has no plain name of up to {MOST_ON_BUTTON} characters");
    let mut buttons = Vec::new();
    for name in from
        .get("buttons")
        .map_or(Ok(&[][..]), |it| list(it, "buttons"))?
    {
        let name = name.as_str().and_then(|name| plain(name, MOST_ON_BUTTON));
        let name = name.ok_or_else(wrong)?;
        // The name is all that says which one somebody pressed.
        if buttons.len() == MOST_BUTTONS || buttons.contains(&name) {
            return Err(format!("buttons are up to {MOST_BUTTONS} different names"));
        }
        buttons.push(name);
    }
    let write = from.get("write").map(|it| switch(it, "write"));
    Ok(OnPhones {
        buttons,
        write: write.transpose()?.unwrap_or_default(),
    })
}

fn read_remembered(from: &Value) -> Result<Value, String> {
    if from.to_string().len() > MOST_REMEMBERED {
        return Err("more than 64 KB to remember".to_owned());
    }
    Ok(from.clone())
}

fn switch(from: &Value, what: &str) -> Result<bool, String> {
    let switch = from.as_bool();
    switch.ok_or_else(|| format!("{what} is not true or false"))
}

/// A number that goes too far is cut to the limit.
fn number(from: &Value, what: &str, room: RangeInclusive<f64>) -> Result<f64, String> {
    let number = from.as_f64();
    let number = number.ok_or_else(|| format!("{what} is not a number"))?;
    Ok(number.clamp(*room.start(), *room.end()).round())
}

fn milliseconds(from: &Value, what: &str, room: RangeInclusive<f64>) -> Result<Duration, String> {
    let time = number(from, what, room)?;
    Ok(Duration::from_millis(time as u64))
}

/// A whole number from 0, such as the one of an entry.
fn count(from: &Value, what: &str) -> Result<u64, String> {
    let number = from.as_f64();
    let number = number.filter(|number| *number >= 0. && number.fract() == 0.);
    let number = number.ok_or_else(|| format!("{what} is not a whole number from 0"))?;
    Ok(number as u64)
}
