//! What a look has. Whether the colours can be read and the files are what they should be is for the app to say, which
//! shows and plays them.

use std::{collections::BTreeMap, sync::Arc};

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
    pub words: BTreeMap<String, Line>,
}

impl Look {
    pub(super) fn read(look: &[u8], files: &Files) -> Result<Self, Unfit> {
        let look = json(look).ok_or(Unfit::BadLook(""))?;
        let file = |field| files.named(&look[field], Unfit::BadLook(field));
        Ok(Self {
            colors: colors(&look)?,
            typeface: file("typeface")?,
            background: file("background")?,
            sounds: Sounds::read(object(&look, "sounds")?, files)?,
            words: words(&look)?,
        })
    }
}

impl Sounds {
    fn read(sounds: &Value, files: &Files) -> Result<Self, Unfit> {
        let file = |field, name| files.named(&sounds[field], Unfit::BadLook(name));
        Ok(Self {
            start: file("start", "sounds.start")?,
            end: file("end", "sounds.end")?,
            countdown: file("countdown", "sounds.countdown")?,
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

fn colors(look: &Value) -> Result<Option<LookColors>, Unfit> {
    match object(look, "colors")? {
        Value::Null => Ok(None),
        colors => all_colors(colors).map(Some),
    }
}

fn all_colors(colors: &Value) -> Result<LookColors, Unfit> {
    let one = |field, name| color(&colors[field]).ok_or(Unfit::BadLook(name));
    Ok(LookColors {
        background: one("background", "colors.background")?,
        surface: one("surface", "colors.surface")?,
        text: one("text", "colors.text")?,
        muted: one("muted", "colors.muted")?,
        accent: one("accent", "colors.accent")?,
        danger: one("danger", "colors.danger")?,
        fireworks: fireworks(&colors["fireworks"]).ok_or(Unfit::BadLook("colors.fireworks"))?,
    })
}

fn fireworks(colors: &Value) -> Option<[Color; 4]> {
    let colors: Option<Vec<_>> = colors.as_array()?.iter().map(color).collect();
    colors?.try_into().ok()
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

fn words(look: &Value) -> Result<BTreeMap<String, Line>, Unfit> {
    let words = object(look, "words")?.as_object().into_iter().flatten();
    let read = |(name, value): (&String, &Value)| {
        let line = Line::read(value, MOST_IN_WORDS).ok_or(Unfit::BadLook("words"))?;
        Ok((name.clone(), line))
    };
    words.map(read).collect()
}
