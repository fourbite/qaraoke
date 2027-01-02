//! The script of a package, with what it needs.

use std::sync::Arc;

use serde_json::Value;

use super::{Unfit, files::Files};

pub const MAX_SCRIPT: usize = 512 * 1024;

/// Where a script draws. docs/plugins.md calls it `place`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DrawsOn {
    /// All around the lyrics, whose place and colours it also chooses.
    Stage,
    /// Below the stage, in the place of the picture that somebody chose.
    Background,
    /// Over both.
    #[default]
    Top,
}

impl DrawsOn {
    /// As `plugin.json` has it.
    pub fn code(self) -> &'static str {
        match self {
            Self::Stage => "stage",
            Self::Background => "background",
            Self::Top => "top",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        let all = [Self::Stage, Self::Background, Self::Top];
        all.into_iter().find(|place| place.code() == code)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawing {
    pub script: String,
    pub on: DrawsOn,
    /// The pictures in the package, with their names. Nobody has looked into them yet. The background of its look is none of them:
    /// that one may be far larger than what a script can draw.
    pub images: Vec<(String, Arc<[u8]>)>,
    /// The same for its sounds, also those of its look.
    pub sounds: Vec<(String, Arc<[u8]>)>,
}

impl Drawing {
    pub(super) fn read(
        script: &[u8],
        place: &Value,
        files: &Files,
        background: Option<&Arc<[u8]>>,
    ) -> Result<Self, Unfit> {
        let on = match place {
            Value::Null => Some(DrawsOn::default()),
            place => place.as_str().and_then(DrawsOn::from_code),
        };
        let on = on.ok_or(Unfit::BadManifest("place"))?;
        let script = str::from_utf8(script).ok();
        let script = script.filter(|script| script.len() <= MAX_SCRIPT && !script.contains('\0'));
        let is_background =
            |content: &Arc<[u8]>| background.is_some_and(|it| Arc::ptr_eq(it, content));
        let all = |endings: &[&str]| -> Vec<_> {
            let all = files.iter().filter(|(name, _)| ends_in(name, endings));
            all.map(|(name, content)| (name.clone(), content.clone()))
                .collect()
        };
        let mut images = all(&["png", "jpg", "jpeg", "webp"]);
        images.retain(|(_, content)| !is_background(content));
        Ok(Self {
            script: script.ok_or(Unfit::BadScript)?.to_owned(),
            on,
            images,
            sounds: all(&["wav"]),
        })
    }
}

fn ends_in(name: &str, endings: &[&str]) -> bool {
    let ending = name.rsplit_once('.').map(|(_, ending)| ending);
    ending.is_some_and(|ending| endings.iter().any(|one| one.eq_ignore_ascii_case(ending)))
}
