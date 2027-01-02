//! Reads the script of a package with its pictures. Nothing here turns one on.

use std::{path::Path, sync::Arc};

use gpui::RenderImage;
use image::{Rgba, RgbaImage};
use qaraoke_engine::Clip;
use qaraoke_plugins::{
    Package, Unfit, hash_of,
    script::{Copies, ImagePixels, Source},
    shown,
};
use serde_json::{Map, Value};

use super::Refusal;
use crate::{background, network::Reach, scripts, shapes::Images};

/// All pictures of a script together, as large as they are kept, and also one of them as it is in the file. They take four bytes for
/// each.
const MOST_PIXELS: u64 = 8_000_000;
const MOST_PICTURES: usize = 32;

/// The frames of all its sounds together, which take eight bytes each: a minute and a half at the usual rate.
const MOST_FRAMES: usize = 4_000_000;

/// Gives `None` for a package without a script.
pub(super) fn read_script(
    package: &Package,
    hash: &str,
) -> Result<Option<scripts::Ready>, Refusal> {
    let Some(drawing) = package.drawing() else {
        return Ok(None);
    };
    let mut left = MOST_PIXELS;
    let (mut names, mut images) = (Vec::new(), Vec::new());
    for (name, file) in &drawing.images {
        if images.len() == MOST_PICTURES {
            return Err(Refusal::Picture(shown(name), background::Refusal::TooLarge));
        }
        let refused = |refusal| Refusal::Picture(shown(name), refusal);
        let image = background::read_plain(file, MOST_PIXELS).map_err(refused)?;
        let size = u64::from(image.width()) * u64::from(image.height());
        left = left
            .checked_sub(size)
            .ok_or_else(|| refused(background::Refusal::TooLarge))?;
        // untested: a picture that was read is whole
        let broken = || Refusal::Picture(shown(name), background::Refusal::Broken);
        images.push(with_copies(image).ok_or_else(broken)?);
        names.push(name.clone());
    }
    Ok(Some(scripts::Ready {
        hash: hash.to_owned(),
        name: package.about().name.clone(),
        on: drawing.on,
        source: Source {
            text: drawing.script.clone(),
            images: names,
            sounds: drawing
                .sounds
                .iter()
                .map(|(name, _)| name.clone())
                .collect(),
        },
        images,
        sounds: read_sounds(&drawing.sounds)?,
        settings: Map::new(),
        remembered: Value::Null,
        hears_voice: false,
        reach: Reach::default(),
    }))
}

fn read_sounds(files: &[(String, Arc<[u8]>)]) -> Result<Vec<Arc<Clip>>, Refusal> {
    let mut left = MOST_FRAMES;
    let sound = |(name, file): &(String, Arc<[u8]>)| {
        let clip = Clip::read(file).ok();
        let room = clip.as_ref().and_then(|clip| left.checked_sub(clip.size()));
        let (clip, room) = clip.zip(room).ok_or_else(|| Refusal::Sound(shown(name)))?;
        left = room;
        Ok(Arc::new(clip))
    };
    files.iter().map(sound).collect()
}

/// All copies together take a third more memory.
pub(crate) fn with_copies(image: RgbaImage) -> Option<Images> {
    let mut next = Some(image);
    let (mut drawn, mut looked_at) = (Vec::new(), Vec::new());
    while let Some(image) = next {
        next = (image.width().max(image.height()) > 1).then(|| half(&image));
        let width = image.width() as usize;
        let image = background::for_display(image);
        looked_at.push(ImagePixels::new(width, Arc::new(Frame(image.clone())))?);
        drawn.push(image);
    }
    let looked_at = Copies::new(looked_at)?;
    Some(Images { drawn, looked_at })
}

/// The same image, half as wide and half as high.
fn half(image: &RgbaImage) -> RgbaImage {
    let [width, height] = [image.width(), image.height()];
    RgbaImage::from_fn(width.div_ceil(2), height.div_ceil(2), |x, y| {
        let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(right, down)| {
            // An odd one ends with a pixel that has none beside it.
            let at = [
                (2 * x + right).min(width - 1),
                (2 * y + down).min(height - 1),
            ];
            image.get_pixel(at[0], at[1]).0.map(u32::from)
        });
        let alpha: u32 = four.iter().map(|pixel| pixel[3]).sum();
        // One that nobody sees has no part in the colour.
        let color = |channel: usize| {
            let sum: u32 = four.iter().map(|pixel| pixel[channel] * pixel[3]).sum();
            ((sum + alpha / 2) / alpha.max(1)) as u8
        };
        Rgba([color(0), color(1), color(2), ((alpha + 2) / 4) as u8])
    })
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
    let package = Package::from_folder(folder)?;
    // A folder has no hash of its own, and two of them are not the same one.
    let script = read_script(&package, &hash_of(package.about().id.as_bytes()))?;
    script.ok_or(Refusal::Package(Unfit::Empty))
}
