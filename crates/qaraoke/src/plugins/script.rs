//! Reads the script of a package with its pictures. Nothing here turns one on, and neither do the settings yet.

use std::{path::Path, sync::Arc};

use gpui::RenderImage;
use qaraoke_plugins::{
    Package, Unfit,
    script::{ImagePixels, Source},
    shown,
};

use super::Refusal;
use crate::{background, scripts};

/// All pictures of a script together. They take four bytes for each.
const MOST_PIXELS: u64 = 8_000_000;
const MOST_PICTURES: usize = 32;

/// Gives `None` for a package without a script.
pub fn read_script(package: &Package, hash: &str) -> Result<Option<scripts::Ready>, Refusal> {
    let Some(drawing) = package.drawing() else {
        return Ok(None);
    };
    let mut left = MOST_PIXELS;
    let (mut names, mut images, mut pixels) = (Vec::new(), Vec::new(), Vec::new());
    for (name, file) in &drawing.images {
        if images.len() == MOST_PICTURES {
            return Err(Refusal::Picture(shown(name), background::Refusal::TooLarge));
        }
        // untested: a picture that was read is whole
        let broken = || Refusal::Picture(shown(name), background::Refusal::Broken);
        let image = background::read_plain(file, left)
            .map_err(|refusal| Refusal::Picture(shown(name), refusal))?;
        left -= u64::from(image.width()) * u64::from(image.height());
        let width = image.width() as usize;
        let image = background::for_display(image);
        // untested: a picture that was read is whole
        let of_guard =
            ImagePixels::new(width, Arc::new(Frame(image.clone()))).ok_or_else(broken)?;
        pixels.push(of_guard);
        images.push(image);
        names.push(name.clone());
    }
    let about = package.about();
    Ok(Some(scripts::Ready {
        hash: hash.to_owned(),
        id: about.id.clone(),
        name: about.name.clone(),
        on: drawing.on,
        source: Source {
            text: drawing.script.clone(),
            images: names,
        },
        images,
        pixels: pixels.into(),
    }))
}

/// The bytes of a picture that is there anyway.
struct Frame(Arc<RenderImage>);

impl AsRef<[u8]> for Frame {
    fn as_ref(&self) -> &[u8] {
        self.0.as_bytes(0).unwrap_or_default()
    }
}

/// The script of the package in this folder, for a measurement.
pub fn script_in(folder: &Path) -> Result<scripts::Ready, Refusal> {
    let script = read_script(&Package::from_folder(folder)?, &"0".repeat(64))?;
    script.ok_or(Refusal::Package(Unfit::Empty))
}
