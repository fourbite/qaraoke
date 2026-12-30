//! What a script hears.

use std::time::Duration;

use serde_json::{Value, json};

/// Each has the place in the song at which it happens.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub at: Duration,
    pub what: What,
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// A song starts, or the screen has got another shape.
    Start {
        /// The height is always 100.
        width: f32,
        title: String,
        is_new_song: bool,
    },
    Line {
        line: usize,
        text: String,
    },
    Beat {
        /// In its bar, from 0.
        beat: u32,
        bar: u32,
        /// Until the next one.
        every: Duration,
    },
    /// The score of the song that has just ended.
    Points {
        points: u8,
    },
    /// Who sings now, and how many songs there were before.
    Next {
        number: u32,
        singer: String,
    },
    Key {
        key: String,
    },
}

impl Event {
    pub fn to_json(&self) -> String {
        let (name, mut event) = match &self.what {
            What::Start { width, title, .. } => (
                "start",
                json!({"width": width, "title": title, "settings": {}}),
            ),
            What::Line { line, text } => ("line", json!({"line": line, "text": text})),
            What::Beat { beat, bar, every } => (
                "beat",
                json!({"beat": beat, "bar": bar, "every": milliseconds(*every)}),
            ),
            What::Points { points } => ("points", json!({"points": points})),
            What::Next { number, singer } => ("next", json!({"number": number, "singer": singer})),
            What::Key { key } => ("key", json!({"key": key})),
        };
        event["what"] = name.into();
        event["at"] = milliseconds(self.at);
        event.to_string()
    }

    /// Whether nobody needs `other` any more that waits to be heard. Of these, only the last one matters.
    pub(super) fn replaces(&self, other: &Self) -> bool {
        use What::{Beat, Line, Start};
        matches!(
            (&self.what, &other.what),
            (Beat { .. }, Beat { .. }) | (Line { .. }, Line { .. }) | (Start { .. }, Start { .. })
        )
    }
}

/// Whole ones, which are easier to read for somebody who makes a script.
fn milliseconds(time: Duration) -> Value {
    (time.as_millis() as u64).into()
}
