//! What a look has. Whether the colours can be read and the files are what they should be is for the app to say, which
//! shows and plays them.

use std::sync::Arc;

use serde_json::Value;

use super::{Files, Line, MOST_IN_WORDS, Unfit, json};

/// Red, green and blue.
pub type Color = [u8; 3];

/// One for each colour of a theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LookColors {
    pub background: Color,
    pub surface: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub danger: Color,
    pub fireworks: [Color; 4],
}

/// Each is the content of a `.wav`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sounds {
    pub start: Option<Arc<[u8]>>,
    pub end: Option<Arc<[u8]>>,
    pub countdown: Option<Arc<[u8]>>,
}

/// Each part can be missing, and is the one of the app then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub colors: Option<LookColors>,
    /// The content of a `.ttf` or `.otf`.
    pub typeface: Option<Arc<[u8]>>,
    /// The content of a picture.
    pub background: Option<Arc<[u8]>>,
    pub sounds: Sounds,
    /// The name of each sentence, and what it says now. The app knows the names.
    pub words: Vec<(String, Line)>,
}

impl Look {
    pub(super) fn read(look: &[u8], files: &Files) -> Result<Self, Unfit> {
        let look = json(look).ok_or(Unfit::BadLook(""))?;
        let file = |value: &Value, field| match value {
            Value::Null => Ok(None),
            Value::String(name) => files.named(name).map(Some),
            _ => Err(Unfit::BadLook(field)),
        };
        let sounds = object(&look, "sounds")?;
        Ok(Self {
            colors: colors(object(&look, "colors")?)?,
            typeface: file(&look["typeface"], "typeface")?,
            background: file(&look["background"], "background")?,
            sounds: Sounds {
                start: file(&sounds["start"], "sounds.start")?,
                end: file(&sounds["end"], "sounds.end")?,
                countdown: file(&sounds["countdown"], "sounds.countdown")?,
            },
            words: words(object(&look, "words")?)?,
        })
    }
}

/// A part of the look with parts of its own, or `null` without one.
fn object<'a>(look: &'a Value, field: &'static str) -> Result<&'a Value, Unfit> {
    match &look[field] {
        part @ (Value::Null | Value::Object(_)) => Ok(part),
        _ => Err(Unfit::BadLook(field)),
    }
}

fn colors(colors: &Value) -> Result<Option<LookColors>, Unfit> {
    if colors.is_null() {
        return Ok(None);
    }
    let one = |field, name| color(&colors[field]).ok_or(Unfit::BadLook(name));
    let fireworks = colors["fireworks"].as_array();
    let fireworks: Option<Vec<_>> = fireworks.and_then(|all| all.iter().map(color).collect());
    let fireworks = fireworks.and_then(|all| all.try_into().ok());
    Ok(Some(LookColors {
        background: one("background", "colors.background")?,
        surface: one("surface", "colors.surface")?,
        text: one("text", "colors.text")?,
        muted: one("muted", "colors.muted")?,
        accent: one("accent", "colors.accent")?,
        danger: one("danger", "colors.danger")?,
        fireworks: fireworks.ok_or(Unfit::BadLook("colors.fireworks"))?,
    }))
}

/// `#FFB224`, in large or small letters.
fn color(value: &Value) -> Option<Color> {
    let digits = value.as_str()?.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    let [_, color @ ..] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
    Some(color)
}

fn words(words: &Value) -> Result<Vec<(String, Line)>, Unfit> {
    let words = words.as_object().into_iter().flatten();
    let read = |(name, value): (&String, &Value)| {
        let line = Line::read(value, MOST_IN_WORDS).ok_or(Unfit::BadLook("words"))?;
        Ok((name.clone(), line))
    };
    words.map(read).collect()
}
