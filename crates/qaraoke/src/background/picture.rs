//! Reads a picture and makes it small and dark enough to be behind text. A picture is as little to be trusted
//! as a song.

use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Cursor, Seek},
    path::{Path, PathBuf},
    time::Duration,
};

use gpui::{ImageFrame, RenderImage};
use image::{
    DynamicImage, ImageDecoder, ImageError, ImageFormat, ImageReader, ImageResult, Rgba, RgbaImage,
    metadata::Orientation,
};
use qaraoke_song::{Catcher, catch};

use crate::theme;

/// Why a picture is not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Or of a kind that we do not read.
    Broken,
    TooLarge,
    /// The copy cannot be written, or not be taken away.
    NotSaved,
}

/// A decoder may read the whole file into memory.
const MOST_IN_FILE: u64 = 64 * 1024 * 1024;

/// Phones and cameras make 24 million. `words.rs` says this number too.
const MOST_PIXELS: u64 = 25_000_000;

/// A pixel can take up to 16 bytes until it is made smaller.
const MOST_IN_MEMORY: u64 = 100_000_000;

/// The longer side that is kept. More is hard to see that far away and in the dark, and takes memory in each
/// window.
const LONGEST: u32 = 2560;

/// The part of a picture that decides how much all of it is dimmed. A few lamps in a photo of a night would
/// leave nothing of the rest otherwise.
const DECIDES: f32 = 0.95;

/// Reads a picture for behind the lyrics. One that was kept comes out as it is.
pub fn read(file: &Path) -> Result<RgbaImage, Refusal> {
    prepared(|| decode(open(file)?, MOST_PIXELS))
}

/// The same for one that is in memory.
pub fn read_bytes(picture: &[u8]) -> Result<RgbaImage, Refusal> {
    prepared(|| decode(in_memory(picture)?, MOST_PIXELS))
}

/// The same without making it darker, and with what can be seen through.
pub fn read_plain(picture: &[u8], most_pixels: u64) -> Result<RgbaImage, Refusal> {
    let read = || Ok(decode(in_memory(picture)?, most_pixels)?.into_rgba8());
    catch(Catcher::Background, read).unwrap_or(Err(Refusal::Broken))
}

fn in_memory(picture: &[u8]) -> Result<ImageReader<Cursor<&[u8]>>, Refusal> {
    known(ImageReader::new(Cursor::new(picture)).with_guessed_format())
}

fn prepared(decode: impl FnOnce() -> Result<DynamicImage, Refusal>) -> Result<RgbaImage, Refusal> {
    let read = || {
        let picture = decode()?;
        let mut picture = on_black(picture);
        darken(&mut picture, theme::brightest_behind_text());
        Ok(picture)
    };
    catch(Catcher::Background, read).unwrap_or(Err(Refusal::Broken))
}

/// The file, with nothing of it decoded yet, when it is of a kind that we read.
fn open(file: &Path) -> Result<ImageReader<BufReader<File>>, Refusal> {
    let about = fs::metadata(file).map_err(|_| Refusal::Broken)?;
    if about.len() > MOST_IN_FILE {
        return Err(Refusal::TooLarge);
    }
    known(ImageReader::open(file).and_then(ImageReader::with_guessed_format))
}

fn known<R: BufRead + Seek>(reader: io::Result<ImageReader<R>>) -> Result<ImageReader<R>, Refusal> {
    let reader = reader.map_err(|_| Refusal::Broken)?;
    // GPUI turns on readers for more kinds, and each is more code that a file can break.
    let is_known = matches!(
        reader.format(),
        Some(ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP)
    );
    if is_known {
        Ok(reader)
    } else {
        Err(Refusal::Broken)
    }
}

fn decode<R: BufRead + Seek>(
    reader: ImageReader<R>,
    most_pixels: u64,
) -> Result<DynamicImage, Refusal> {
    let mut decoder = reader.into_decoder().map_err(refusal)?;
    let (width, height) = decoder.dimensions();
    let pixels = u64::from(width) * u64::from(height);
    if pixels > most_pixels || decoder.total_bytes() > MOST_IN_MEMORY {
        return Err(Refusal::TooLarge);
    }
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let picture = DynamicImage::from_decoder(decoder).map_err(refusal)?;
    let mut picture = if width.max(height) > LONGEST {
        // The other ways to do this make a copy with four times as many bytes first.
        picture.thumbnail(LONGEST, LONGEST)
    } else {
        picture
    };
    picture.apply_orientation(orientation);
    Ok(picture)
}

fn refusal(error: ImageError) -> Refusal {
    match error {
        ImageError::Limits(_) => Refusal::TooLarge,
        _ => Refusal::Broken,
    }
}

/// What can be seen through is dark.
fn on_black(picture: DynamicImage) -> RgbaImage {
    let mut picture = picture.into_rgba8();
    for Rgba([red, green, blue, alpha]) in picture.pixels_mut() {
        for channel in [red, green, blue] {
            *channel = (u16::from(*channel) * u16::from(*alpha) / 255) as u8;
        }
        *alpha = 255;
    }
    picture
}

/// Dims a picture until no pixel is brighter than `limit`, a luminance from 0 to 1. One that is dark enough
/// stays as it is.
fn darken(picture: &mut RgbaImage, limit: f32) {
    let linear: [f32; 256] = std::array::from_fn(|value| theme::linear(value as f32 / 255.));
    let luminance = |Rgba([red, green, blue, _]): &Rgba<u8>| {
        theme::luminance([red, green, blue].map(|value| linear[usize::from(*value)]))
    };
    let mut all: Vec<f32> = picture.pixels().map(luminance).collect();
    if all.is_empty() {
        return;
    }
    let decides = ((all.len() - 1) as f32 * DECIDES) as usize;
    let (_, usual, _) = all.select_nth_unstable_by(decides, f32::total_cmp);
    let whole = (limit / *usual).min(1.);
    for pixel in picture.pixels_mut() {
        let dimmed = luminance(pixel) * whole;
        let part = whole * (limit / dimmed).min(1.);
        if part < 1. {
            let [red, green, blue, _] = &mut pixel.0;
            for channel in [red, green, blue] {
                let value = theme::from_linear(linear[usize::from(*channel)] * part);
                // Rounded down, so that it is never above the limit.
                *channel = (value * 255.) as u8;
            }
        }
    }
}

/// Puts a picture into this file. The one before stays when that does not work.
pub fn keep(picture: &RgbaImage, file: &Path) -> Result<(), Refusal> {
    let write = || -> ImageResult<()> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        picture.save_with_format(unfinished(file), ImageFormat::Png)?;
        Ok(fs::rename(unfinished(file), file)?)
    };
    write().map_err(|_| Refusal::NotSaved)
}

/// Nothing of the picture is left, also when the app ended while it wrote one.
pub fn remove(file: &Path) -> Result<(), Refusal> {
    for file in [&unfinished(file), file] {
        match fs::remove_file(file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(Refusal::NotSaved),
            _ => {}
        }
    }
    Ok(())
}

fn unfinished(file: &Path) -> PathBuf {
    file.with_extension("new")
}

pub fn for_display(mut picture: RgbaImage) -> RenderImage {
    let (width, height) = picture.dimensions();
    for Rgba([red, _, blue, _]) in picture.pixels_mut() {
        std::mem::swap(red, blue);
    }
    let frame = ImageFrame::from_bgra(width, height, picture.into_raw(), Duration::ZERO);
    // A picture without pixels does not come out of a decoder.
    RenderImage::from_frames(frame)
}

#[cfg(test)]
mod tests;
