use std::{
    path::PathBuf,
    sync::atomic::{AtomicU32, Ordering},
};

use gpui::rgb;
use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};

use super::*;
use crate::theme::Theme;

/// A folder for one test, gone at the end.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("qaraoke-picture-{}-{number}", std::process::id());
        let folder = Self(std::env::temp_dir().join(name));
        fs::create_dir_all(&folder.0).unwrap();
        folder
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let file = self.0.join(name);
        fs::write(&file, bytes).unwrap();
        file
    }

    fn picture(&self, picture: &RgbaImage) -> PathBuf {
        let file = self.0.join("original.png");
        picture.save(&file).unwrap();
        file
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn made(width: u32, height: u32, color: impl Fn(u32, u32) -> [u8; 3]) -> RgbaImage {
    RgbaImage::from_fn(width, height, |x, y| {
        let [red, green, blue] = color(x, y);
        Rgba([red, green, blue, 255])
    })
}

/// The lowest contrast of any text of any theme with any pixel.
fn lowest_contrast(picture: &RgbaImage) -> f32 {
    let texts = Theme::ALL.map(Theme::colors);
    let texts = texts.map(|it| [it.text, it.muted, it.accent, it.danger]);
    let mut colors: Vec<_> = picture.pixels().copied().collect();
    colors.sort_unstable_by_key(|color| color.0);
    colors.dedup();
    let contrasts = colors.iter().flat_map(|Rgba([red, green, blue, _])| {
        let behind = rgb(u32::from_be_bytes([0, *red, *green, *blue]));
        let texts = texts.iter().flatten();
        texts.map(move |text| theme::contrast(*text, behind))
    });
    contrasts.fold(f32::INFINITY, f32::min)
}

fn read_made(picture: &RgbaImage) -> RgbaImage {
    let folder = Folder::new();
    read(&folder.picture(picture)).unwrap()
}

#[test]
fn every_text_can_be_read_on_every_pixel_of_any_picture() {
    let mut random = fastrand::Rng::with_seed(23);
    let noise: Vec<[u8; 3]> = (0..64 * 64)
        .map(|_| random.u32(..).to_be_bytes())
        .map(|[a, b, c, _]| [a, b, c])
        .collect();
    let checks = |x: u32, y: u32| [if (x + y).is_multiple_of(2) { 255 } else { 0 }; 3];
    let pictures = [
        ("white", made(64, 64, |_, _| [255; 3])),
        ("checks", made(64, 64, checks)),
        ("noise", made(64, 64, |x, y| noise[(y * 64 + x) as usize])),
        ("grey", made(256, 1, |x, _| [x as u8; 3])),
        ("red", made(256, 1, |x, _| [x as u8, 0, 0])),
        ("green", made(256, 1, |x, _| [0, x as u8, 0])),
        ("blue", made(256, 1, |x, _| [0, 0, x as u8])),
        ("yellow", made(256, 1, |x, _| [255, 255, x as u8])),
        ("one pixel", made(1, 1, |_, _| [255; 3])),
    ];
    for (name, picture) in pictures {
        let lowest = lowest_contrast(&read_made(&picture));
        assert!(lowest >= 4.5, "{name}: {lowest}");
    }
}

#[test]
fn a_picture_is_not_darker_than_it_has_to_be() {
    let white = read_made(&made(8, 8, |_, _| [255; 3]));
    let lowest = lowest_contrast(&white);
    assert!(lowest < 4.6, "{lowest}");
    let dark = made(16, 16, |x, y| [x as u8, y as u8, 40]);
    assert_eq!(read_made(&dark), dark);
}

#[test]
fn a_few_lamps_leave_the_night_as_it_is() {
    let night = made(
        100,
        1,
        |x, _| if x < 3 { [255, 240, 200] } else { [20, 24, 40] },
    );
    let read = read_made(&night);
    assert!(lowest_contrast(&read) >= 4.5);
    assert_eq!(read.get_pixel(50, 0).0, [20, 24, 40, 255]);
    // They keep their colour.
    let [red, green, blue, _] = read.get_pixel(0, 0).0;
    assert!(red > green && green > blue, "{red} {green} {blue}");
}

#[test]
fn what_can_be_seen_through_is_dark() {
    let glass = RgbaImage::from_pixel(4, 4, Rgba([255, 255, 255, 0]));
    assert_eq!(read_made(&glass).get_pixel(0, 0).0, [0, 0, 0, 255]);
}

#[test]
fn a_large_picture_gets_smaller_and_keeps_its_shape() {
    let sizes = [
        ((5000, 100), (2560, 51)),
        ((30, 3000), (26, 2560)),
        ((2560, 9), (2560, 9)),
    ];
    for ((width, height), expected) in sizes {
        let read = read_made(&made(width, height, |_, _| [30; 3]));
        assert_eq!(read.dimensions(), expected);
    }
}

/// A phone that was held upright writes a picture that lies on its side, and says so.
#[test]
fn a_picture_stands_the_way_it_was_taken() {
    let folder = Folder::new();
    // TIFF, one entry: 0x0112 is the orientation, and 6 is a quarter turn to the right.
    let exif = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
    let lying = made(20, 10, |x, _| if x < 10 { [40, 0, 0] } else { [0, 0, 40] });
    let mut file = Vec::new();
    let mut encoder = PngEncoder::new(&mut file);
    encoder.set_exif_metadata(exif.to_vec()).unwrap();
    encoder
        .write_image(&lying, 20, 10, ExtendedColorType::Rgba8)
        .unwrap();
    let standing = read(&folder.file("phone.png", &file)).unwrap();
    assert_eq!(standing.dimensions(), (10, 20));
    assert_eq!(standing.get_pixel(5, 0).0, [40, 0, 0, 255]);
    assert_eq!(standing.get_pixel(5, 19).0, [0, 0, 40, 255]);
}

#[test]
fn photos_and_pictures_from_the_web_open_too() {
    let folder = Folder::new();
    let picture = DynamicImage::from(made(16, 16, |_, _| [40, 20, 20])).into_rgb8();
    for name in ["photo.jpg", "web.webp"] {
        let file = folder.0.join(name);
        picture.save(&file).unwrap();
        let [red, green, _, _] = read(&file).unwrap().get_pixel(8, 8).0;
        assert!(red.abs_diff(40) < 4 && green.abs_diff(20) < 4, "{name}");
    }
}

fn png(picture: &RgbaImage) -> Vec<u8> {
    let mut file = io::Cursor::new(Vec::new());
    picture.write_to(&mut file, ImageFormat::Png).unwrap();
    file.into_inner()
}

/// A small file that says it is this large.
fn png_that_says(width: u32, height: u32) -> Vec<u8> {
    let mut file = png(&made(2, 2, |_, _| [9; 3]));
    file[16..20].copy_from_slice(&width.to_be_bytes());
    file[20..24].copy_from_slice(&height.to_be_bytes());
    let sum = file[12..29].iter().fold(u32::MAX, |sum, byte| {
        (0..8).fold(sum ^ u32::from(*byte), |sum, _| {
            (sum >> 1) ^ (0xEDB8_8320 * (sum & 1))
        })
    });
    file[29..33].copy_from_slice(&(!sum).to_be_bytes());
    file
}

#[test]
fn what_is_no_picture_is_refused() {
    let folder = Folder::new();
    let whole = png(&made(64, 64, |x, y| [x as u8, y as u8, (x * y) as u8]));
    let files = [
        folder.file("text.png", b"not a picture"),
        folder.file("empty.png", b""),
        folder.file("cut.png", &whole[..whole.len() / 2]),
        // GPUI could read this kind.
        folder.file("moving.gif", b"GIF89a\x01\0\x01\0\0\0\0;"),
        folder.0.join("missing.png"),
        folder.0.clone(),
    ];
    for file in files {
        assert_eq!(read(&file), Err(Refusal::Broken), "{file:?}");
    }
}

#[test]
fn damaged_files_never_panic_out_of_it() {
    let folder = Folder::new();
    let mut random = fastrand::Rng::with_seed(23);
    let picture = DynamicImage::from(made(24, 24, |x, y| [x as u8, y as u8, 90])).into_rgb8();
    for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP] {
        let mut file = io::Cursor::new(Vec::new());
        picture.write_to(&mut file, format).unwrap();
        let file = file.into_inner();
        for _ in 0..100 {
            let mut damaged = file.clone();
            for _ in 0..random.usize(1..6) {
                let place = random.usize(..damaged.len());
                damaged[place] = random.u8(..);
            }
            damaged.truncate(random.usize(damaged.len() / 2..=damaged.len()));
            if let Ok(read) = read(&folder.file("damaged", &damaged)) {
                assert!(lowest_contrast(&read) >= 4.5);
            }
        }
    }
}

#[test]
fn what_is_too_large_is_refused_before_it_is_decoded() {
    let folder = Folder::new();
    // One that is not too large is broken, because it has only four pixels.
    let edge = folder.file("edge.png", &png_that_says(5000, 5000));
    assert_eq!(read(&edge), Err(Refusal::Broken));
    let pixels = folder.file("pixels.png", &png_that_says(5001, 5000));
    let most = folder.file("most.png", &png_that_says(0x7FFF_FFFF, 0x7FFF_FFFF));
    let long = folder.file("long.png", &png(&made(2, 2, |_, _| [9; 3])));
    let file = fs::OpenOptions::new().write(true).open(&long).unwrap();
    file.set_len(MOST_IN_FILE + 1).unwrap();
    for file in [pixels, most, long] {
        assert_eq!(read(&file), Err(Refusal::TooLarge), "{file:?}");
    }
}

#[test]
fn a_picture_that_was_kept_comes_out_as_it_is() {
    let folder = Folder::new();
    let picture = read_made(&made(64, 64, |x, y| [x as u8 * 4, y as u8 * 4, 200]));
    let file = folder.0.join("data").join("background.png");
    // Also the first time, before anything else made the folder.
    for _ in 0..2 {
        keep(&picture, &file).unwrap();
        assert_eq!(read(&file).as_ref(), Ok(&picture));
    }
    assert!(!unfinished(&file).exists());
}

#[test]
fn a_copy_that_cannot_be_written_leaves_the_one_before() {
    let folder = Folder::new();
    let file = folder.0.join("background.png");
    let before = made(2, 2, |_, _| [9; 3]);
    keep(&before, &file).unwrap();
    fs::create_dir(unfinished(&file)).unwrap();
    let new = made(2, 2, |_, _| [20; 3]);
    assert_eq!(keep(&new, &file), Err(Refusal::NotSaved));
    assert_eq!(read(&file), Ok(before));
}

#[test]
fn nothing_is_left_of_a_picture_that_is_taken_away() {
    let folder = Folder::new();
    let file = folder.0.join("background.png");
    keep(&made(2, 2, |_, _| [9; 3]), &file).unwrap();
    fs::write(unfinished(&file), "half").unwrap();
    // The second time there is nothing to do.
    for _ in 0..2 {
        assert_eq!(remove(&file), Ok(()));
        assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 0);
    }
    fs::create_dir(&file).unwrap();
    assert_eq!(remove(&file), Err(Refusal::NotSaved));
}
