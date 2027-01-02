//! Packages for the tests. What a look does to the app is in the tests of the window.

pub mod fonts;

use std::path::PathBuf;

use qaraoke_plugins::Package;
use serde_json::{Value, json};

use super::*;
use crate::scripts;

/// Colours that no theme of ours has. The fireworks are the last four.
pub const COLORS: [&str; 10] = [
    "#100A04", "#201409", "#FDF7EF", "#B0A595", "#4FC3F7", "#FF8E80", "#4FC3F7", "#FF8E80",
    "#FFD54F", "#AED581",
];

pub fn colors_json(colors: [&str; 10]) -> Value {
    let [
        background,
        surface,
        text,
        muted,
        accent,
        danger,
        fireworks @ ..,
    ] = colors;
    json!({
        "background": background, "surface": surface, "text": text, "muted": muted,
        "accent": accent, "danger": danger, "fireworks": fireworks,
    })
}

/// A `.wav` of one channel with this strength, from -1 to 1, all the time.
pub fn wav(milliseconds: u32, strength: f32) -> Vec<u8> {
    const RATE: u32 = 8000;
    let sample = ((strength * 32_000.) as i16).to_le_bytes();
    let data = sample.repeat((milliseconds * RATE / 1000) as usize);
    let mut file = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
    file.extend([RATE, 2 * RATE].map(u32::to_le_bytes).concat());
    file.extend(b"\x02\0\x10\0data");
    file.extend((data.len() as u32).to_le_bytes());
    file.extend(data);
    file
}

pub fn png(color: [u8; 3]) -> Vec<u8> {
    let picture = image::RgbImage::from_pixel(32, 20, image::Rgb(color));
    let mut file = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut file, image::ImageFormat::Png)
        .unwrap();
    file.into_inner()
}

/// The content of a `.qaraoke` file with this look and these other files.
pub fn packed(look: &Value, files: &[(&str, &[u8])]) -> Vec<u8> {
    let manifest = json!({
        "api": 1, "id": "test-look", "name": "Test", "about": "Made for a test", "version": "1",
        "by": "Nobody", "license": "CC0-1.0", "look": "look.json",
    });
    let (manifest, look) = (manifest.to_string(), look.to_string());
    let own = [
        ("plugin.json", manifest.as_bytes()),
        ("look.json", look.as_bytes()),
    ];
    zip(&[&own[..], files].concat())
}

/// The content of a `.qaraoke` file with this script, for `place`, and these other files.
pub fn scripted(id: &str, place: &str, script: &str, files: &[(&str, &[u8])]) -> Vec<u8> {
    let manifest = json!({
        "api": 1, "id": format!("test-{id}"), "name": {"th": format!("ไทย {id}"), "en": id},
        "about": "Made for a test", "version": "1", "by": "Nobody", "license": "CC0-1.0",
        "script": "script.js", "place": place,
    });
    let manifest = manifest.to_string();
    let own = [
        ("plugin.json", manifest.as_bytes()),
        ("script.js", script.as_bytes()),
    ];
    zip(&[&own[..], files].concat())
}

/// The same, ready to run.
pub fn ready_script(
    id: &str,
    place: &str,
    script: &str,
    files: &[(&str, &[u8])],
) -> scripts::Ready {
    let ready = script_of(&scripted(id, place, script, files));
    ready.unwrap_or_else(|refusal| panic!("{refusal:?}"))
}

/// Reads only the script of a package.
fn script_of(file: &[u8]) -> Result<scripts::Ready, Refusal> {
    let script = read_script(&Package::from_zip(file)?, &hash_of(file))?;
    Ok(script.expect("it has a script"))
}

/// Files that are not made smaller.
pub fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut zip, mut list) = (Vec::new(), Vec::new());
    for (name, content) in files {
        let size = content.len() as u32;
        let mut about = [0; 8].to_vec();
        about.extend(
            [checksum(content), size, size]
                .map(u32::to_le_bytes)
                .concat(),
        );
        about.extend((name.len() as u16).to_le_bytes());
        let start = zip.len() as u32;
        zip.extend(
            [
                b"PK\x03\x04\x14\0",
                &about[..],
                &[0; 2],
                name.as_bytes(),
                content,
            ]
            .concat(),
        );
        list.extend([b"PK\x01\x02\x14\0\x14\0", &about[..], &[0; 12]].concat());
        list.extend([&start.to_le_bytes(), name.as_bytes()].concat());
    }
    let (count, start, size) = (files.len() as u16, zip.len() as u32, list.len() as u32);
    zip.extend([&list[..], b"PK\x05\x06\0\0\0\0"].concat());
    zip.extend([count, count].map(u16::to_le_bytes).concat());
    zip.extend([size, start].map(u32::to_le_bytes).concat());
    zip.extend([0; 2]);
    zip
}

fn checksum(bytes: &[u8]) -> u32 {
    let step = |rest: u32, _| (rest >> 1) ^ (0xEDB8_8320 * (rest & 1));
    let byte = |rest: u32, byte: &u8| (0..8).fold(rest ^ u32::from(*byte), step);
    !bytes.iter().fold(u32::MAX, byte)
}

fn refusal(look: Value, files: &[(&str, &[u8])]) -> Refusal {
    match Ready::new(&packed(&look, files)) {
        Ok(_) => panic!("{look} is taken"),
        Err(refusal) => refusal,
    }
}

#[test]
fn each_part_that_does_not_fit_has_its_own_reason() {
    let mut close = COLORS;
    close[3] = "#606060";
    let too_close = Refusal::TooClose([Token::Muted, Token::Background]);
    assert_eq!(
        refusal(json!({"colors": colors_json(close)}), &[]),
        too_close
    );

    let text: &[(&str, &[u8])] = &[("a.txt", b"only text")];
    assert_eq!(
        refusal(json!({"typeface": "a.txt"}), text),
        Refusal::Typeface
    );
    let broken = Refusal::Background(background::Refusal::Broken);
    assert_eq!(refusal(json!({"background": "a.txt"}), text), broken);
    for name in ["start", "end", "countdown"] {
        let look = json!({"sounds": {name: "a.txt"}});
        assert_eq!(refusal(look, text), Refusal::Sound(name.to_owned()));
    }
    let words = json!({"words": {"idle": "a", "press_enter": "b"}});
    assert_eq!(refusal(words, &[]), Refusal::Words("press_enter".into()));
    let missing = Refusal::Package(Unfit::Missing("b".into()));
    assert_eq!(refusal(json!({"typeface": "b"}), &[]), missing);
}

#[test]
fn a_picture_that_is_too_large_is_told_apart() {
    let mut picture = png([0; 3]);
    // Its width, which the checksum behind it does not fit any more. The size is looked at first.
    picture[16..20].copy_from_slice(&30_000_u32.to_be_bytes());
    picture[20..24].copy_from_slice(&30_000_u32.to_be_bytes());
    let head = checksum(&picture[12..29]).to_be_bytes();
    picture[29..33].copy_from_slice(&head);
    let refused = refusal(json!({"background": "a.png"}), &[("a.png", &picture)]);
    assert_eq!(refused, Refusal::Background(background::Refusal::TooLarge));
}

/// The folder in `plugins` goes through what every package goes through.
#[test]
fn our_own_look_fits() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/temple-fair");
    let package = Package::from_folder(&folder).unwrap();
    let ready = Ready::of(&package, "0".repeat(64)).unwrap_or_else(|refusal| panic!("{refusal:?}"));
    assert_eq!(package.about().name.english, "Temple fair");
    let ready = ready.look.expect("it is a look");
    assert!(ready.colors.is_some() && ready.background.is_some());
    let Clips {
        start,
        end,
        countdown,
    } = &ready.clips;
    assert!(start.is_some() && end.is_some() && countdown.is_some());
    assert_ne!(ready.words, Changed::default());
}

/// The package in `plugins`, as somebody would send it.
pub fn our_own() -> Vec<u8> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/temple-fair");
    let files = fs::read_dir(folder).unwrap().map(|file| {
        let path: PathBuf = file.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        (name, fs::read(path).unwrap())
    });
    let mut files: Vec<_> = files.collect();
    files.sort();
    let files: Vec<_> = files
        .iter()
        .map(|(name, file)| (name.as_str(), &file[..]))
        .collect();
    zip(&files)
}

fn black(width: u32, height: u32) -> Vec<u8> {
    let picture = image::GrayImage::new(width, height);
    let mut file = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut file, image::ImageFormat::Png)
        .unwrap();
    file.into_inner()
}

#[test]
fn a_look_with_a_large_background_can_have_a_script() {
    let manifest = json!({
        "api": 1, "id": "abc", "name": "a", "about": "a", "version": "1", "by": "a", "license": "a",
        "look": "look.json", "script": "script.js",
    });
    let (large, small) = (black(4000, 2001), black(9, 9));
    let package = zip(&[
        ("plugin.json", manifest.to_string().as_bytes()),
        ("look.json", br#"{"background": "a.png"}"#),
        ("script.js", b""),
        ("a.png", &large),
        ("b.png", &small),
    ]);
    let script = script_of(&package).unwrap_or_else(|refusal| panic!("{refusal:?}"));
    assert_eq!(script.source.images, ["b.png"]);
    assert!(
        Ready::new(&package)
            .unwrap()
            .look
            .unwrap()
            .background
            .is_some()
    );
}

/// Each counts as large as it is kept, whichever comes first.
#[test]
fn two_pictures_fit_in_both_orders() {
    // The first one is made smaller, to 2560 x 500.
    let (wide, high) = (black(5120, 1000), black(2560, 2500));
    for (a, b) in [(&wide, &high), (&high, &wide)] {
        let files = [("a.png", &a[..]), ("b.png", &b[..])];
        assert!(script_of(&scripted("a", "top", "", &files)).is_ok());
    }
    let files = [("a.png", &black(8001, 1000)[..])];
    let refused = script_of(&scripted("a", "top", "", &files)).err();
    let too_large = Refusal::Picture("a.png".into(), background::Refusal::TooLarge);
    assert_eq!(refused, Some(too_large));
}

#[test]
fn the_pictures_of_a_script_have_room_for_eight_million_pixels_together() {
    let picture = black;
    let (half, more) = (picture(2000, 2000), picture(2000, 2001));
    let read = |files: &[(&str, &[u8])]| script_of(&scripted("a", "top", "", files));
    let fits = read(&[("a.png", &half), ("b.png", &half)]).unwrap_or_else(|it| panic!("{it:?}"));
    assert_eq!(fits.source.images, ["a.png", "b.png"]);
    let refused = read(&[("a.png", &half), ("b.png", &more)]).err();
    let too_large = Refusal::Picture("b.png".into(), background::Refusal::TooLarge);
    assert_eq!(refused, Some(too_large));
    let small = picture(1, 1);
    let names: Vec<_> = (10..43).map(|number| format!("{number}.png")).collect();
    let files: Vec<_> = names
        .iter()
        .map(|name| (name.as_str(), &small[..]))
        .collect();
    assert!(read(&files[..32]).is_ok());
    let too_many = Refusal::Picture("42.png".into(), background::Refusal::TooLarge);
    assert_eq!(read(&files).err(), Some(too_many));
}

/// Each pixel is the mean of four, and one that nobody sees through has more of the colour.
#[test]
fn a_picture_has_copies_that_are_half_as_large() {
    let pixels = [
        [[10, 0, 0, 255], [20, 0, 0, 255], [200, 0, 0, 100]],
        [[32, 0, 0, 255], [41, 0, 0, 0], [100, 0, 0, 50]],
        [[7, 0, 0, 3], [9, 0, 0, 0], [50, 60, 70, 1]],
    ];
    let bytes = pixels.as_flattened().as_flattened().to_vec();
    let images = with_copies(image::RgbaImage::from_raw(3, 3, bytes).unwrap()).unwrap();
    let copies: Vec<_> = images.drawn.iter().map(|it| it.as_bytes(0)).collect();
    assert_eq!(copies.len(), 3);
    // Blue comes first.
    let half = [
        [0, 0, 21, 191],
        [0, 0, 167, 75],
        [0, 0, 7, 2],
        [70, 60, 50, 1],
    ];
    assert_eq!(copies[1], Some(half.as_flattened()));
    assert_eq!(copies[2].map(<[u8]>::len), Some(4));
}

/// The ones for the tests go through what every package goes through.
#[test]
fn the_scripts_to_try_fit() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../qaraoke-plugins/examples/scripts");
    for name in ["truck", "teams", "paper", "greedy"] {
        let ready = script_in(&folder.join(name)).unwrap_or_else(|refusal| panic!("{refusal:?}"));
        assert!(!ready.source.text.is_empty(), "{name}");
    }
    let look = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/temple-fair");
    let empty = Refusal::Package(Unfit::Empty);
    assert_eq!(script_in(&look).err(), Some(empty));
}

#[test]
fn a_package_with_only_a_script_has_no_look() {
    let ready = Ready::new(&scripted("a", "stage", "", &[])).unwrap_or_else(|it| panic!("{it:?}"));
    assert!(ready.look.is_none() && ready.script.is_some());
    assert_eq!(ready.added.place(), Some(DrawsOn::Stage));
    assert!(!ready.added.has_look());
}

#[test]
fn a_look_is_not_taken_with_a_script_that_is_broken() {
    let name = format!("qaraoke-both-{}.qaraoke", std::process::id());
    let file = std::env::temp_dir().join(name);
    let manifest = json!({
        "api": 1, "id": "abc", "name": "a", "about": "a", "version": "1", "by": "a", "license": "a",
        "look": "look.json", "script": "script.js",
    });
    let manifest = manifest.to_string();
    let offer = |picture: &[u8]| {
        let content = zip(&[
            ("plugin.json", manifest.as_bytes()),
            ("look.json", b"{}"),
            ("script.js", b""),
            ("a.png", picture),
        ]);
        fs::write(&file, content).unwrap();
        let offer = Offer::read(&file).map(|_| ());
        fs::remove_file(&file).unwrap();
        offer
    };
    assert_eq!(offer(&png([0; 3])), Ok(()));
    let broken = Refusal::Picture("a.png".into(), background::Refusal::Broken);
    assert_eq!(offer(b"no picture"), Err(broken));
}

#[test]
fn the_sounds_of_a_script_open_and_have_an_end_together() {
    let with = |files: &[(&str, &[u8])]| script_of(&scripted("a", "top", "", files));
    let (short, long) = (wav(100, 0.5), wav(10_000, 0.5));
    let ready =
        with(&[("a.wav", &short), ("b/c.WAV", &long)]).unwrap_or_else(|it| panic!("{it:?}"));
    assert_eq!(ready.source.sounds, ["a.wav", "b/c.WAV"]);
    let sizes: Vec<_> = ready.sounds.iter().map(|clip| clip.size()).collect();
    assert_eq!(sizes, [800, 80_000]);
    let refused = |files: &[(&str, &[u8])]| with(files).err();
    let broken = refused(&[("a.wav", &short), ("bad.wav", b"RIFF")]);
    assert_eq!(broken, Some(Refusal::Sound("bad.wav".to_owned())));
    // Fifty of the long ones are four million frames.
    let names: Vec<_> = (0..51).map(|number| format!("{number:02}.wav")).collect();
    let mut files: Vec<_> = names.iter().map(|name| (name.as_str(), &*long)).collect();
    assert_eq!(refused(&files), Some(Refusal::Sound("50.wav".to_owned())));
    files.pop();
    assert_eq!(refused(&files), None);
}
