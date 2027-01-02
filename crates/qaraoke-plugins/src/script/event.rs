//! What a script hears.

use std::{mem, time::Duration};

use qaraoke_song::LyricLine;
use serde::{Serialize, Serializer};
use serde_json::{Map, Value, json};

/// Each has the place in the song at which it happens, and when that is on the clock of the app.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub at: Duration,
    /// Since some moment before the first event. It stands still for nothing.
    pub now: Duration,
    pub what: What,
}

/// How the song is played now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Tuning {
    /// In semitones.
    pub key: i8,
    /// In percent.
    pub speed: u8,
    /// Whether the guide melody is on.
    pub guide: bool,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            key: 0,
            speed: 100,
            guide: true,
        }
    }
}

/// A song that waits in the queue.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Waiting {
    pub id: u64,
    pub title: String,
    pub artist: String,
    pub singer: String,
    /// The script that hears it has put it there.
    pub own: bool,
}

/// A song that a search has found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Found {
    /// What [`QueueAct::Add`](super::QueueAct::Add) takes.
    pub song: u64,
    pub title: String,
    pub artist: String,
}

/// Why something that a script asked for was not done.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Why {
    /// Somebody has just pressed a key for the same.
    Person,
    /// It did too much in the last minute. It hears this once, and then nothing until it may do something again.
    Many,
    /// Enough songs of it wait.
    Full,
    /// The song or the entry is not there, or is none of its own.
    Gone,
    /// It is no time for that, as when the countdown fills the screen or nobody is there.
    Now,
}

/// The names of the fields are those that a script sees. A text that is not known is empty.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "what", rename_all = "lowercase")]
pub enum What {
    /// A song starts, or the screen has got another shape.
    Start {
        /// The height is always 100.
        width: f32,
        title: String,
        artist: String,
        /// At its own speed.
        #[serde(serialize_with = "milliseconds")]
        length: Duration,
        #[serde(flatten)]
        tuning: Tuning,
        /// How many songs there were before this one.
        number: u32,
        /// Who sings it, or nothing.
        singer: String,
        /// What somebody answered to the questions of its package, by the id of each.
        settings: Map<String, Value>,
        /// What it asked for with `remember` last, or null.
        remembered: Value,
        #[serde(skip)]
        is_new_song: bool,
    },
    Line {
        line: usize,
        text: String,
        /// The pieces of the text that have a time of their own, each with that.
        times: Vec<Piece>,
    },
    Beat {
        /// In its bar, from 0.
        beat: u32,
        bar: u32,
        /// Until the next one.
        #[serde(serialize_with = "milliseconds")]
        every: Duration,
    },
    /// The key, the speed or the guide melody is another one.
    Tune(Tuning),
    /// The song stands still.
    Pause,
    /// It goes on.
    Play,
    /// A song has ended.
    End {
        /// Without one when nobody sang into a microphone, and when somebody left the song before its end.
        points: Option<u8>,
        /// The one of that song. A script may never have heard its start.
        number: u32,
    },
    /// Another song waits, or one less, or they have another order.
    Queue {
        /// The first ones.
        songs: Vec<Waiting>,
        /// How many there are.
        count: usize,
    },
    /// The answer to [`Act::Search`](super::Act::Search).
    Found { search: String, songs: Vec<Found> },
    /// One that it asked for.
    Key {
        /// As in [`FreeKey::name`](super::FreeKey::name).
        key: String,
    },
    /// A guest pressed one of its buttons or wrote something. One of the two is empty.
    Phone {
        button: String,
        text: String,
        /// The one that the guest gave. Nobody checked who it is.
        name: String,
    },
    /// The time that it asked for has come.
    Wake,
    /// What a microphone hears.
    Voice {
        /// From 0 to 1, as an ear hears it.
        loud: f32,
        /// As in MIDI, when somebody sings.
        high: Option<f32>,
    },
    /// Something that it asked for was not done.
    Refused {
        /// The name of the [`Act`](super::Act).
        #[serde(rename = "do")]
        act: &'static str,
        why: Why,
    },
}

/// A piece of a line, from this time on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Piece(
    #[serde(serialize_with = "milliseconds")] pub Duration,
    pub String,
);

/// The characters of a line that are sung at the same time, each with that.
pub fn pieces(line: &LyricLine) -> Vec<Piece> {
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

impl What {
    /// As a script sees it.
    pub fn name(&self) -> String {
        let name = json!(self)["what"].take();
        name.as_str().unwrap_or_default().to_owned()
    }
}

impl Event {
    pub fn to_json(&self) -> String {
        let mut event = json!(self.what);
        event["at"] = (self.at.as_millis() as u64).into();
        event["now"] = (self.now.as_millis() as u64).into();
        event.to_string()
    }

    pub(super) fn begins_song(&self) -> bool {
        matches!(
            self.what,
            What::Start {
                is_new_song: true,
                ..
            }
        )
    }

    /// Whether nobody needs it any more when another song begins.
    pub(super) fn is_about_song(&self) -> bool {
        use What::{Beat, Line, Pause, Play, Start, Tune, Voice};
        matches!(
            self.what,
            Start { .. } | Line { .. } | Beat { .. } | Tune(_) | Pause | Play | Voice { .. }
        )
    }

    /// Whether somebody sent it from a phone, at a time of their own.
    pub(super) fn is_from_guest(&self) -> bool {
        matches!(self.what, What::Phone { .. })
    }

    /// Whether a script that is far behind hears it too. It would know something wrong for good without it, or never wake again.
    pub(super) fn is_needed(&self) -> bool {
        use What::{End, Pause, Play, Queue, Start, Tune, Wake};
        matches!(
            self.what,
            Start { .. } | End { .. } | Queue { .. } | Tune(_) | Pause | Play | Wake
        )
    }

    /// Whether nobody needs `other` any more that waits to be heard. Of these, only the last one matters.
    pub(super) fn replaces(&self, other: &Self) -> bool {
        use What::{Beat, Line, Pause, Play, Queue, Start, Tune, Voice, Wake};
        let only_last = matches!(
            self.what,
            Start { .. } | Line { .. } | Beat { .. } | Tune(_) | Queue { .. } | Wake | Voice { .. }
        );
        let both_about_rest =
            |one: &What, other: &What| matches!((one, other), (Pause | Play, Pause | Play));
        both_about_rest(&self.what, &other.what)
            || (only_last && mem::discriminant(&self.what) == mem::discriminant(&other.what))
    }
}

/// Whole ones, which are easier to read for somebody who makes a script.
fn milliseconds<S: Serializer>(time: &Duration, to: S) -> Result<S::Ok, S::Error> {
    to.serialize_u64(time.as_millis() as u64)
}
