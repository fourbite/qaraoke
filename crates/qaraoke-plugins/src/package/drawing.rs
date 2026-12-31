//! The script of a package, with what it needs.

use std::sync::Arc;

use serde_json::Value;

use super::{Unfit, files::Files};

const MAX_SCRIPT: usize = 512 * 1024;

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawing {
    pub script: String,
    pub on: DrawsOn,
    /// Every picture in the package, with its name. Nobody has looked into them yet.
    pub images: Vec<(String, Arc<[u8]>)>,
}

impl Drawing {
    pub(super) fn read(script: &[u8], place: &Value, files: &Files) -> Result<Self, Unfit> {
        let on = match place.as_str() {
            None if place.is_null() => DrawsOn::default(),
            Some("stage") => DrawsOn::Stage,
            Some("background") => DrawsOn::Background,
            Some("top") => DrawsOn::Top,
            _ => return Err(Unfit::BadManifest("place")),
        };
        let script = str::from_utf8(script).ok();
        let script = script.filter(|script| script.len() <= MAX_SCRIPT && !script.contains('\0'));
        let is_image = |name: &str| {
            let ending = name.rsplit_once('.').map(|(_, ending)| ending);
            let ending = ending.unwrap_or_default().to_ascii_lowercase();
            matches!(ending.as_str(), "png" | "jpg" | "jpeg" | "webp")
        };
        let images = files.iter().filter(|(name, _)| is_image(name));
        Ok(Self {
            script: script.ok_or(Unfit::BadScript)?.to_owned(),
            on,
            images: images
                .map(|(name, content)| (name.clone(), content.clone()))
                .collect(),
        })
    }
}
