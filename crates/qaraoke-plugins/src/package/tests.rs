use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU32, Ordering},
};

use serde_json::json;

use super::*;

pub const MANIFEST_TEXT: &str = r#"{"api": 1, "id": "parade-truck", "name": {"th": "เวทีรถแห่", "en": "Parade truck"},
    "about": "A look", "version": "1.2", "by": "Somebody", "license": "CC0-1.0", "look": "look.json"}"#;

const COLORS: &str = r##""colors": {"background": "#000001", "surface": "#000002", "text": "#0000ff", "muted": "#00ff00",
    "accent": "#FF0000", "danger": "#010203", "fireworks": ["#000003", "#000004", "#000005", "#000006"]}"##;

fn look_text() -> String {
    let words = r#""words": {"next_song": " ต่อไป ", "idle": {"th": "ก", "en": "a"}}"#;
    let sounds = r#""sounds": {"start": "sounds/start.wav", "countdown": "sounds/start.wav"}"#;
    format!(
        r#"{{{COLORS}, "typeface": "a.ttf", "background": "ภาพ.png", {sounds}, {words}, "more": 1}}"#
    )
}

/// How a file is packed, and what is said about it.
#[derive(Clone)]
pub struct Packed {
    pub name: Vec<u8>,
    pub content: Vec<u8>,
    pub is_deflated: bool,
    pub mode: u32,
    pub flags: u16,
}

pub fn packed(name: &str, content: &[u8]) -> Packed {
    Packed {
        name: name.into(),
        content: content.into(),
        is_deflated: true,
        mode: 0,
        flags: 0,
    }
}

pub fn whole() -> Vec<Packed> {
    let look = look_text();
    let mut files = [
        ("plugin.json", MANIFEST_TEXT.as_bytes()),
        ("look.json", look.as_bytes()),
        ("a.ttf", b"letters"),
        ("ภาพ.png", b"picture"),
        ("sounds/start.wav", b"sound"),
    ]
    .map(|(name, content)| packed(name, content))
    .to_vec();
    files[2].is_deflated = false;
    files
}

fn deflated(content: &[u8]) -> Vec<u8> {
    let level = flate2::Compression::default();
    let mut encoder = flate2::read::DeflateEncoder::new(content, level);
    let mut packed = Vec::new();
    std::io::Read::read_to_end(&mut encoder, &mut packed).unwrap();
    packed
}

/// The numbers that both places have for a file.
fn numbers(file: &Packed, body: &[u8]) -> Vec<u8> {
    let mut checksum = flate2::Crc::new();
    checksum.update(&file.content);
    let method: u16 = if file.is_deflated { 8 } else { 0 };
    let sizes = [checksum.sum(), body.len() as u32, file.content.len() as u32];
    let mut bytes = [file.flags, method, 0, 0].map(u16::to_le_bytes).concat();
    bytes.extend(sizes.map(u32::to_le_bytes).concat());
    bytes.extend((file.name.len() as u16).to_le_bytes());
    bytes
}

pub fn zip(files: &[Packed]) -> Vec<u8> {
    let (mut zip, mut list) = (Vec::new(), Vec::new());
    for file in files {
        let body = if file.is_deflated {
            deflated(&file.content)
        } else {
            file.content.clone()
        };
        let numbers = numbers(file, &body);
        let start = zip.len() as u32;
        zip.extend(
            [
                b"PK\x03\x04\x14\0",
                &numbers[..],
                &[0; 2],
                &file.name,
                &body,
            ]
            .concat(),
        );
        let after = [
            &[0; 6][..],
            &(file.mode << 16).to_le_bytes(),
            &start.to_le_bytes(),
        ]
        .concat();
        list.extend(
            [
                b"PK\x01\x02\x14\0\x14\0",
                &numbers[..],
                &[0; 2],
                &after,
                &file.name,
            ]
            .concat(),
        );
    }
    let (count, start, size) = (files.len() as u16, zip.len() as u32, list.len() as u32);
    zip.extend(list);
    zip.extend(b"PK\x05\x06\0\0\0\0");
    zip.extend([count, count].map(u16::to_le_bytes).concat());
    zip.extend([size, start].map(u32::to_le_bytes).concat());
    zip.extend([0; 2]);
    zip
}

fn read(files: &[Packed]) -> Result<Package, Unfit> {
    Package::from_zip(&zip(files))
}

/// The whole package with another content of this file.
fn with(name: &str, content: impl AsRef<[u8]>) -> Result<Package, Unfit> {
    let mut files = whole();
    let file = files.iter_mut().find(|file| file.name == name.as_bytes());
    file.unwrap().content = content.as_ref().to_vec();
    read(&files)
}

fn with_field(field: &str, value: Value) -> Result<Package, Unfit> {
    let mut manifest: Value = serde_json::from_str(MANIFEST_TEXT).unwrap();
    manifest[field] = value;
    with("plugin.json", manifest.to_string())
}

fn with_in_look(field: &str, value: Value) -> Result<Package, Unfit> {
    let mut look: Value = serde_json::from_str(&look_text()).unwrap();
    *look.pointer_mut(field).unwrap() = value;
    with("look.json", look.to_string())
}

/// The whole package and one more file.
fn and(file: Packed) -> Result<Package, Unfit> {
    read(&[whole(), vec![file]].concat())
}

struct Folder(PathBuf);

impl Folder {
    fn new(files: &[Packed]) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("qaraoke-package-{}-{number}", std::process::id());
        let folder = Self(std::env::temp_dir().join(name));
        for file in files {
            let path = folder.0.join(str::from_utf8(&file.name).unwrap());
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, &file.content).unwrap();
        }
        folder
    }

    fn read(&self) -> Result<Package, Unfit> {
        Package::from_folder(&self.0)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_package_is_the_same_from_a_file_and_from_its_folder() {
    let package = read(&whole()).unwrap();
    let both = |thai: &str, english: &str| Line {
        thai: thai.into(),
        english: english.into(),
    };
    let about = PackageAbout {
        id: "parade-truck".into(),
        name: both("เวทีรถแห่", "Parade truck"),
        about: both("A look", "A look"),
        version: "1.2".into(),
        by: "Somebody".into(),
        license: "CC0-1.0".into(),
        page: None,
        uses: Vec::new(),
        questions: Vec::new(),
    };
    assert_eq!(package.about(), &about);
    let sound: Option<std::sync::Arc<[u8]>> = Some(b"sound"[..].into());
    let look = Look {
        colors: Some(LookColors {
            background: [0, 0, 1],
            surface: [0, 0, 2],
            text: [0, 0, 255],
            muted: [0, 255, 0],
            accent: [255, 0, 0],
            danger: [1, 2, 3],
            fireworks: [[0, 0, 3], [0, 0, 4], [0, 0, 5], [0, 0, 6]],
        }),
        typeface: Some(b"letters"[..].into()),
        background: Some(b"picture"[..].into()),
        sounds: Sounds {
            start: sound.clone(),
            end: None,
            countdown: sound,
        },
        words: [
            ("idle".into(), both("ก", "a")),
            ("next_song".into(), both("ต่อไป", "ต่อไป")),
        ]
        .into(),
    };
    assert_eq!(package.look(), Some(&look));
    assert_eq!(Folder::new(&whole()).read(), Ok(package));
}

#[test]
fn a_look_can_have_a_part_only_and_a_script_none() {
    let look = with("look.json", "{}").unwrap();
    let look = look.look().unwrap();
    assert!(look.colors.is_none() && look.words.is_empty());
    assert_eq!(look.sounds, Sounds::default());
    let mut script: Value = serde_json::from_str(MANIFEST_TEXT).unwrap();
    script["script"] = script["look"].take();
    assert_eq!(
        with("plugin.json", script.to_string()).unwrap().look(),
        None
    );
}

#[test]
fn a_manifest_that_does_not_fit_says_which_part() {
    assert_eq!(read(&whole()[1..]), Err(Unfit::NoManifest));
    for text in ["", "{", "[]", &format!("{{{}}}", " ".repeat(64 * 1024))] {
        assert_eq!(with("plugin.json", text), Err(Unfit::BadManifest("")));
    }
    let full = format!(
        "{MANIFEST_TEXT}{}",
        " ".repeat(64 * 1024 - MANIFEST_TEXT.len())
    );
    assert!(with("plugin.json", &full).is_ok());
    assert_eq!(with("plugin.json", full + " "), Err(Unfit::BadManifest("")));
    for field in ["api", "id", "name", "about", "version", "by", "license"] {
        for wrong in [Value::Null, json!([1])] {
            let result = with_field(field, wrong);
            assert_eq!(result, Err(Unfit::BadManifest(field)), "{field}");
        }
    }
    for field in ["page", "look", "script"] {
        assert_eq!(with_field(field, json!(1)), Err(Unfit::BadManifest(field)));
    }
    assert_eq!(with_field("api", json!(2)), Err(Unfit::OtherApi(2)));
    assert_eq!(with_field("look", Value::Null), Err(Unfit::Empty));
    let page = with_field("page", json!("https://example.com")).unwrap();
    assert_eq!(page.about().page.as_deref(), Some("https://example.com"));
}

#[test]
fn an_id_is_3_to_40_small_letters_digits_and_hyphens() {
    for id in ["abc", "a-1", &"a".repeat(40)] {
        assert_eq!(with_field("id", json!(id)).unwrap().about().id, id);
    }
    for id in ["", "ab", "Abc", "a b", "a_b", "รถแห่", &"a".repeat(41)] {
        assert_eq!(with_field("id", json!(id)), Err(Unfit::BadId), "{id}");
    }
}

#[test]
fn a_text_is_one_line_that_hides_nothing_and_not_too_long() {
    let limits = [("name", 40), ("about", 200), ("version", 20)];
    for (field, most) in limits
        .into_iter()
        .chain([("by", 40), ("license", 40), ("page", 200)])
    {
        assert!(
            with_field(field, json!("ก".repeat(most))).is_ok(),
            "{field}"
        );
        let long = with_field(field, json!("ก".repeat(most + 1)));
        assert_eq!(long, Err(Unfit::BadManifest(field)));
    }
    let hidden = [
        "\n",
        "\u{202e}",
        "\u{200b}",
        "\u{2028}",
        "\u{feff}",
        "\u{e0041}",
        "\u{fe0f}",
        "\u{17b4}",
        "\u{17b5}",
        "\u{2800}",
        "\u{fffc}",
        "\u{1bca0}",
        "\u{1bca3}",
        "\u{1d173}",
        "\u{1d17a}",
    ];
    let hidden = hidden.map(|letter| format!("a{letter}b"));
    for text in hidden.iter().map(String::as_str).chain(["", "  "]) {
        let result = with_field("name", json!(text));
        assert_eq!(result, Err(Unfit::BadManifest("name")), "{text:?}");
        let result = with_in_look("/words/idle/en", json!(text));
        assert_eq!(result, Err(Unfit::BadLook("words")), "{text:?}");
    }
    assert!(with_in_look("/words/idle", json!("ก".repeat(60))).is_ok());
    let long = with_in_look("/words/idle", json!("ก".repeat(61)));
    assert_eq!(long, Err(Unfit::BadLook("words")));
}

#[test]
fn a_look_that_does_not_fit_says_which_part() {
    assert_eq!(with("look.json", "[]"), Err(Unfit::BadLook("")));
    let fields = [
        "colors.background",
        "colors.surface",
        "colors.text",
        "colors.muted",
        "colors.accent",
        "colors.danger",
        "colors.fireworks",
    ];
    for field in fields {
        let place = format!("/{}", field.replace('.', "/"));
        for wrong in [
            json!(null),
            json!("#12345"),
            json!("1234567"),
            json!("#+12345"),
            json!(["#123456"]),
        ] {
            let result = with_in_look(&place, wrong);
            assert_eq!(result, Err(Unfit::BadLook(field)), "{field}");
        }
    }
    for field in ["colors", "typeface", "background", "sounds", "words"] {
        let result = with_in_look(&format!("/{field}"), json!(1));
        assert_eq!(result, Err(Unfit::BadLook(field)), "{field}");
    }
    for field in ["start", "end", "countdown"] {
        let result = with_in_look("/sounds", json!({field: 1}));
        let Err(Unfit::BadLook(said)) = result else {
            panic!("{field} is taken");
        };
        assert_eq!(said, format!("sounds.{field}"));
    }
}

#[test]
fn a_file_that_is_named_has_to_be_there() {
    let missing = || Err(Unfit::Missing("b.png".into()));
    assert_eq!(with_field("look", json!("b.png")), missing());
    assert_eq!(with_field("script", json!("b.png")), missing());
    for place in ["/typeface", "/background", "/sounds/start"] {
        assert_eq!(with_in_look(place, json!("b.png")), missing(), "{place}");
    }
}

#[test]
fn a_package_has_up_to_200_files_and_32_mb() {
    let mut files = whole();
    files.extend((files.len()..200).map(|number| packed(&number.to_string(), b"")));
    assert!(read(&files).is_ok());
    assert!(Folder::new(&files).read().is_ok());
    files.push(packed("one more", b""));
    assert_eq!(read(&files), Err(Unfit::TooManyFiles));
    assert_eq!(Folder::new(&files).read(), Err(Unfit::TooManyFiles));

    let mut files = whole();
    let used: usize = files.iter().map(|file| file.content.len()).sum();
    files.push(packed("large", &vec![0; 32 * 1024 * 1024 - used]));
    assert!(read(&files).is_ok());
    assert!(Folder::new(&files).read().is_ok());
    files.last_mut().unwrap().content.push(0);
    assert_eq!(read(&files), Err(Unfit::TooLarge));
    assert_eq!(Folder::new(&files).read(), Err(Unfit::TooLarge));
}

#[test]
fn a_file_has_up_to_16_mb() {
    let mut file = packed("large", &[]);
    file.is_deflated = false;
    let empty = zip(&[whole(), vec![file.clone()]].concat()).len();
    file.content = vec![1; 16 * 1024 * 1024 - empty];
    assert!(and(file.clone()).is_ok());
    file.content.push(1);
    assert_eq!(and(file.clone()), Err(Unfit::TooLarge));

    let zip = zip(&[whole(), vec![file]].concat());
    let mut file = packed("large.qaraoke", &zip);
    let folder = Folder::new(std::slice::from_ref(&file));
    let path = folder.0.join("large.qaraoke");
    assert_eq!(Package::read_file(&path), Err(Unfit::TooLarge));
    file.content.pop();
    fs::write(&path, &file.content).unwrap();
    assert_eq!(Package::read_file(&path), Ok(file.content));
    let nowhere = Package::read_file(&folder.0.join("nowhere"));
    assert_eq!(nowhere, Err(Unfit::Unreadable));
}

#[test]
fn a_name_never_leads_out_of_the_package() {
    let long = "a".repeat(201);
    let names = [
        "../a",
        "a/../../b",
        "..",
        ".",
        "a/./b",
        "/a",
        "a//b",
        "",
        "C:/a",
        "C:a",
        "\\\\pc\\a",
        "..\\a",
        "a\0b",
        "a\n",
        &long,
    ];
    for name in names {
        let result = and(packed(name, b""));
        assert!(matches!(result, Err(Unfit::BadName(_))), "{name:?}");
    }
    let mut file = packed("", b"");
    file.name = vec![b'a', 0xFF];
    assert_eq!(and(file), Err(Unfit::BadName("a\u{fffd}".into())));
    for name in ["a..b", "...", ".DS_Store", &"a".repeat(200)] {
        assert!(and(packed(name, b"")).is_ok(), "{name}");
    }
}

#[test]
fn a_link_is_no_file_and_a_folder_is_fine() {
    let entry = |name, content: &[u8], mode| Packed {
        mode,
        ..packed(name, content)
    };
    for mode in [0o120_777, 0o060_644, 0o010_644, 0o040_755] {
        let link = and(entry("link", b"/etc/passwd", mode));
        assert_eq!(link, Err(Unfit::NoFile("link".into())), "{mode:o}");
    }
    assert!(and(entry("file", b"text", 0o100_644)).is_ok());
    assert!(and(entry("more/", b"", 0o040_755)).is_ok());
    assert!(and(entry("more/", b"", 0)).is_ok());
    for (content, mode) in [(&b"text"[..], 0), (b"", 0o120_777), (b"", 0o100_644)] {
        let folder = and(entry("more/", content, mode));
        assert_eq!(folder, Err(Unfit::NoFile("more/".into())));
    }
    assert_eq!(and(entry("../", b"", 0)), Err(Unfit::BadName("..".into())));
}

#[cfg(unix)]
#[test]
fn a_link_in_a_folder_is_not_followed() {
    let folder = Folder::new(&whole());
    std::os::unix::fs::symlink("/etc", folder.0.join("sounds/link")).unwrap();
    assert_eq!(folder.read(), Err(Unfit::NoFile("sounds/link".into())));
}

#[test]
fn a_folder_that_is_not_there_or_of_another_kind_is_refused() {
    let folder = Folder::new(&whole());
    let nowhere = Package::from_folder(&folder.0.join("nowhere"));
    assert_eq!(nowhere, Err(Unfit::Unreadable));
    // Itself and the one with the sounds count too.
    let add = |number: usize| fs::create_dir(folder.0.join(number.to_string())).unwrap();
    (2..200).for_each(add);
    assert!(folder.read().is_ok());
    add(200);
    assert_eq!(folder.read(), Err(Unfit::TooManyFiles));
}

#[test]
fn the_same_name_twice_is_refused() {
    let again = and(packed("look.json", b"{}"));
    assert_eq!(again, Err(Unfit::SameName("look.json".into())));
}

/// The app shows it, so it is as plain and short as every other text.
#[test]
fn a_name_that_does_not_fit_is_said_without_what_hides() {
    let long = "a".repeat(1000);
    for (name, said) in [("../a\n\u{202e}b", "../ab"), (&long, &long[..60])] {
        assert_eq!(and(packed(name, b"")), Err(Unfit::BadName(said.into())));
        let missing = with_field("look", json!(name));
        assert_eq!(missing, Err(Unfit::Missing(said.into())));
    }
}

/// Where the numbers of a file are, in front of it and in the list: its packed size, and its size.
const LOCAL_SIZES: [usize; 2] = [18, 22];
const LISTED_SIZES: [usize; 2] = [20, 24];

fn add_to(zip: &mut [u8], at: usize, by: i32) {
    let bytes: &mut [u8; 4] = (&mut zip[at..at + 4]).try_into().unwrap();
    *bytes = u32::from_le_bytes(*bytes)
        .wrapping_add_signed(by)
        .to_le_bytes();
}

fn list_start(zip: &[u8]) -> usize {
    let start = zip.len() - 6;
    u32::from_le_bytes(zip[start..start + 4].try_into().unwrap()) as usize
}

#[test]
fn a_size_that_is_a_lie_is_refused() {
    let good = zip(&whole());
    let list = list_start(&good);
    for by in [-1, 1, 1000, i32::MIN] {
        for (local, listed) in LOCAL_SIZES.into_iter().zip(LISTED_SIZES) {
            for (in_front, in_list) in [(true, false), (false, true), (true, true)] {
                let mut zip = good.clone();
                if in_front {
                    add_to(&mut zip, local, by);
                }
                if in_list {
                    add_to(&mut zip, list + listed, by);
                }
                let result = Package::from_zip(&zip);
                let expected = [Err(Unfit::BrokenZip), Err(Unfit::TooLarge)];
                assert!(expected.contains(&result), "{by} at {local}: {result:?}");
            }
        }
    }
}

/// 200 MB of nothing in 200 KB, which say that they are a hundred bytes.
#[test]
fn a_file_that_grows_without_an_end_is_stopped() {
    let mut zip = zip(&[packed("bomb", &vec![0; 200 * 1024 * 1024])]);
    assert!(zip.len() < 250 * 1024);
    assert_eq!(Package::from_zip(&zip), Err(Unfit::TooLarge));
    let list = list_start(&zip);
    for at in [LOCAL_SIZES[1], list + LISTED_SIZES[1]] {
        zip[at..at + 4].copy_from_slice(&100_u32.to_le_bytes());
    }
    assert_eq!(Package::from_zip(&zip), Err(Unfit::BrokenZip));
}

#[test]
fn files_that_share_their_bytes_are_refused() {
    let mut files = whole();
    files.extend([packed("one", b"same"), packed("two", b"same")]);
    let mut zip = zip(&files);
    // The last one in the list says that it is where the one before is.
    let end = zip.len() - 22;
    let (two, one) = (end - 49, end - 2 * 49);
    let place: [u8; 4] = zip[one + 42..one + 46].try_into().unwrap();
    zip[two + 42..two + 46].copy_from_slice(&place);
    assert_eq!(Package::from_zip(&zip), Err(Unfit::BrokenZip));
    // With the same name too, it is found before anything is unpacked.
    zip[two + 46..two + 49].copy_from_slice(b"one");
    assert_eq!(Package::from_zip(&zip), Err(Unfit::BrokenZip));
}

/// The same bytes under one name in front of them and another one inside are found by where they are.
#[test]
fn a_file_inside_of_another_one_is_refused() {
    let inner = zip(&[packed("inner", b"text")]);
    let mut outer = packed("outer", &inner);
    outer.is_deflated = false;
    let files = [whole(), vec![outer, packed("inner", b"text")]].concat();
    let mut zip = zip(&files);
    assert!(Package::from_zip(&zip).is_ok());
    let listed = zip.len() - 22 - 51;
    let outer = zip
        .windows(9)
        .position(|bytes| bytes == b"outerPK\x03\x04")
        .unwrap() as u32
        + 5;
    zip[listed + 42..listed + 46].copy_from_slice(&outer.to_le_bytes());
    assert_eq!(Package::from_zip(&zip), Err(Unfit::BrokenZip));
}

#[test]
fn what_is_changed_or_cannot_be_read_here_is_refused() {
    let mut damaged = zip(&whole());
    let at = damaged.windows(7).position(|bytes| bytes == b"letters");
    damaged[at.unwrap()] = b'L';
    assert_eq!(Package::from_zip(&damaged), Err(Unfit::BrokenZip));

    let flagged = |flags| {
        and(Packed {
            flags,
            ..packed("a", b"a")
        })
    };
    for flags in [1, 1 << 5, 1 << 6, 1 << 13] {
        assert_eq!(flagged(flags), Err(Unfit::BrokenZip), "{flags}");
    }
    for flags in [0b110, 1 << 3, 1 << 11] {
        assert!(flagged(flags).is_ok(), "{flags}");
    }

    // Another way to pack, which both places agree on.
    let mut other = zip(&whole());
    let list = list_start(&other);
    (other[8], other[list + 10]) = (12, 12);
    assert_eq!(Package::from_zip(&other), Err(Unfit::BrokenZip));

    // Something behind the end of what is packed.
    let hidden = zip_of(&[deflated(b"text"), b"more".to_vec()].concat(), b"text");
    assert_eq!(Package::from_zip(&hidden), Err(Unfit::BrokenZip));
}

/// A zip with one file that is packed like this.
fn zip_of(body: &[u8], content: &[u8]) -> Vec<u8> {
    let mut file = packed("a", body);
    file.is_deflated = false;
    let mut zip = zip(&[file]);
    let list = list_start(&zip);
    let mut checksum = flate2::Crc::new();
    checksum.update(content);
    for (method, numbers) in [(8, 14), (list + 10, list + 16)] {
        zip[method] = 8;
        zip[numbers..numbers + 4].copy_from_slice(&checksum.sum().to_le_bytes());
        zip[numbers + 8..numbers + 12].copy_from_slice(&(content.len() as u32).to_le_bytes());
    }
    zip
}

/// 16 MB of parts with nothing in them would take half a minute.
#[test]
fn a_file_that_is_packed_far_larger_than_it_is_is_refused() {
    // Eight bytes as they are, with five in front of them that say so. Before it, parts of five bytes without any.
    let packed = |empty: usize| {
        let nothing = [0, 0, 0, 0xFF, 0xFF].repeat(empty);
        let content = [&[1, 8, 0, 0xF7, 0xFF][..], b"contents"].concat();
        zip_of(&[nothing, content].concat(), b"contents")
    };
    // 73 bytes are an eighth and 64 more than 8.
    assert_eq!(Package::from_zip(&packed(12)), Err(Unfit::NoManifest));
    assert_eq!(Package::from_zip(&packed(13)), Err(Unfit::BrokenZip));
}

#[test]
fn a_zip_that_takes_too_long_is_refused() {
    let zip = zip(&whole());
    let unpack = |patience| super::zip::unpack_within(&zip, patience).map(|_| ());
    assert_eq!(unpack(std::time::Duration::ZERO), Err(Unfit::BrokenZip));
    assert_eq!(unpack(std::time::Duration::from_secs(60)), Ok(()));
}

#[test]
fn the_sizes_can_come_after_a_file() {
    let mut file = packed("plugin.json", MANIFEST_TEXT.as_bytes());
    file.flags = 1 << 3;
    let mut files = whole();
    files[0] = file;
    let mut zip = zip(&files);
    zip[14..26].fill(0);
    assert!(Package::from_zip(&zip).is_ok());
    // Without that sign, nothing is no size.
    let list = list_start(&zip);
    (zip[6], zip[list + 8]) = (0, 0);
    assert_eq!(Package::from_zip(&zip), Err(Unfit::BrokenZip));
}

/// Programs put the time or a remark there. Both are skipped, in front of the file and in the list.
#[test]
fn what_programs_add_to_a_file_is_skipped() {
    let mut zip = zip(&[packed("plugin.json", MANIFEST_TEXT.as_bytes())]);
    let whole_error = Package::from_zip(&zip);
    assert_eq!(whole_error, Err(Unfit::Missing("look.json".into())));
    let (list, end) = (list_start(&zip), zip.len() - 22);
    // Two bytes more, and a remark of three.
    (zip[list + 30], zip[list + 32]) = (2, 3);
    zip[end + 12] += 5;
    zip.splice(end..end, [1; 5]);
    assert_eq!(Package::from_zip(&zip), whole_error);
}

#[test]
fn the_end_can_have_a_comment_and_has_to_be_right() {
    let good = zip(&whole());
    let end = good.len() - 22;
    let with_comment = |comment: &[u8]| {
        let mut zip = good.clone();
        zip[end + 20..].copy_from_slice(&(comment.len() as u16).to_le_bytes());
        [zip, comment.to_vec()].concat()
    };
    assert!(Package::from_zip(&with_comment(b"made by hand")).is_ok());
    assert!(Package::from_zip(&with_comment(&[b'a'; 65_535])).is_ok());
    let more = [&good[..], b"more"].concat();
    assert_eq!(Package::from_zip(&more), Err(Unfit::BrokenZip));
    // Its number of parts and files, and the size and the place of the list.
    for at in [4, 6, 8, 10, 12, 16] {
        let mut zip = good.clone();
        zip[end + at] ^= 1;
        assert_eq!(Package::from_zip(&zip), Err(Unfit::BrokenZip), "{at}");
    }
    let mut both = good.clone();
    (both[end + 8], both[end + 10]) = (1, 1);
    assert_eq!(Package::from_zip(&both), Err(Unfit::BrokenZip));
    for empty in [&b""[..], b"PK\x05\x06", b"no zip at all, but long enough"] {
        assert_eq!(Package::from_zip(empty), Err(Unfit::BrokenZip));
    }
}

/// A package with only a script, for this place.
fn scripted(place: Value, script: &[u8]) -> Result<Package, Unfit> {
    let mut manifest: Value = serde_json::from_str(MANIFEST_TEXT).unwrap();
    manifest["look"] = Value::Null;
    manifest["script"] = json!("script.js");
    manifest["place"] = place;
    read(&[
        packed("plugin.json", manifest.to_string().as_bytes()),
        packed("script.js", script),
        packed("a/cat.PNG", b"cat"),
        packed("b.webp", b"b"),
        packed("notes.txt", b"notes"),
        packed("sounds/HORN.WAV", b"horn"),
        packed("wav", b"no ending"),
    ])
}

#[test]
fn a_script_comes_with_its_place_and_the_pictures_of_the_package() {
    let package = scripted(json!("stage"), "// คำ".as_bytes()).unwrap();
    assert!(package.look().is_none());
    let drawing = package.drawing().unwrap();
    assert_eq!(drawing.script, "// คำ");
    let names: Vec<_> = drawing.images.iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["a/cat.PNG", "b.webp"]);
    assert_eq!(*drawing.images[0].1, *b"cat");
    let sounds: Vec<_> = drawing.sounds.iter().map(|(name, _)| name).collect();
    assert_eq!(sounds, ["sounds/HORN.WAV"]);
    for (place, on) in [
        (json!("stage"), DrawsOn::Stage),
        (json!("background"), DrawsOn::Background),
        (json!("top"), DrawsOn::Top),
        (Value::Null, DrawsOn::Top),
    ] {
        let package = scripted(place, b"").unwrap();
        assert_eq!(package.drawing().unwrap().on, on);
    }
    assert!(read(&whole()).unwrap().drawing().is_none());
}

#[test]
fn the_background_of_a_look_is_no_picture_of_the_script() {
    let mut files = whole();
    let more = r#""look": "own.json", "script": "script.js""#;
    files[0].content = MANIFEST_TEXT.replace(r#""look": "look.json""#, more).into();
    files.push(packed("own.json", br#"{"background": "a/large.png"}"#));
    files.push(packed("script.js", b""));
    // Another file with the same content is one.
    files.push(packed("a/large.png", b"large"));
    files.push(packed("same.png", b"large"));
    let package = read(&files).unwrap();
    assert_eq!(
        package.look().unwrap().background.as_deref(),
        Some(&b"large"[..])
    );
    let images = &package.drawing().unwrap().images;
    let has = |name: &str| images.iter().any(|(it, _)| it == name);
    assert!(has("same.png") && !has("a/large.png"));
}

#[test]
fn a_script_that_is_no_text_or_too_long_is_refused() {
    let top = || json!("top");
    for place in [json!("front"), json!(1), json!([])] {
        assert_eq!(
            scripted(place, b"").unwrap_err(),
            Unfit::BadManifest("place")
        );
    }
    assert!(scripted(top(), &[b' '; 512 * 1024]).is_ok());
    for script in [&[b' '; 512 * 1024 + 1][..], &[0xFF], b"a\0b"] {
        assert_eq!(scripted(top(), script).unwrap_err(), Unfit::BadScript);
    }
}

#[test]
fn a_package_says_what_it_asks_and_what_it_may_use() {
    let with = |more: &str| {
        let mut files = whole();
        let manifest = MANIFEST_TEXT.replace(r#""look": "look.json""#, more);
        files[0].content = manifest.into();
        files.push(packed("script.js", b"draw"));
        Package::from_zip(&zip(&files))
    };
    let package = with(
        r#""look": "look.json", "script": "script.js", "uses": {"home": true},
        "settings": [{"id": "lamp", "name": "Lamp", "kind": "switch", "start": true}]"#,
    )
    .unwrap();
    assert!(package.has_script());
    assert_eq!(package.about().uses, [Use::Home]);
    assert_eq!(package.about().questions[0].name.thai, "Lamp");
    let plain = with(r#""look": "look.json""#).unwrap();
    assert!(!plain.has_script() && plain.look().is_some());
    assert!(plain.about().uses.is_empty() && plain.about().questions.is_empty());
    for (field, value) in [("uses", r#"{"files": true}"#), ("settings", "[1]")] {
        let refused = with(&format!(r#""look": "look.json", "{field}": {value}"#));
        assert_eq!(refused, Err(Unfit::BadManifest(field)));
    }
}

/// Somebody makes a package in a folder that has more in it.
#[test]
fn what_is_for_the_one_who_makes_it_stays_out() {
    let folder = Folder::new(&whole());
    let clean = crate::Packed::from_folder(&folder.0).unwrap();
    let stamps = || crate::stamps(&folder.0).unwrap();
    let before = stamps();
    let used = |limit| {
        let used = clean.used.iter().find(|one| one.limit == limit);
        used.map(|one| (one.used, one.most))
    };
    use crate::script::Limit;
    assert_eq!(before.len(), whole().len());
    assert_eq!(used(Limit::Files), Some((before.len() as f32, 200.)));
    let size: usize = whole().iter().map(|file| file.content.len()).sum();
    assert_eq!(used(Limit::Unpacked), Some((size as f32 / 1048576., 32.)));
    let packed = clean.file.len() as f32 / 1048576.;
    assert_eq!(used(Limit::Packed), Some((packed, 16.)));
    assert_eq!(used(Limit::Script), None);
    for name in [
        "README.md",
        "qaraoke.d.ts",
        ".DS_Store",
        "sounds/Thumbs.db",
        "Desktop.ini",
    ] {
        fs::write(folder.0.join(name), "more").unwrap();
    }
    fs::create_dir(folder.0.join(".git")).unwrap();
    fs::write(folder.0.join(".git/a:b"), "more").unwrap();
    let packed = crate::Packed::from_folder(&folder.0).unwrap();
    assert_eq!(packed.file, clean.file);
    assert_eq!(packed.package, folder.read().unwrap());
    assert_eq!(packed.package, Package::from_zip(&packed.file).unwrap());
    assert_eq!(stamps(), before);
    // A file that grows, and one that is new.
    fs::write(folder.0.join("sounds/more.txt"), "a").unwrap();
    let more = stamps();
    assert_eq!(more.len(), before.len() + 1);
    fs::write(folder.0.join("sounds/more.txt"), "ab").unwrap();
    assert_ne!(stamps(), more);
    assert_eq!(
        crate::stamps(&folder.0.join("nowhere")),
        Err(Unfit::Unreadable)
    );
}

#[test]
fn a_reason_knows_its_file_and_its_line() {
    let folder = Folder::new(&[]);
    fs::create_dir_all(&folder.0).unwrap();
    let write = |name: &str, text: &str| fs::write(folder.0.join(name), text).unwrap();
    let place = |unfit: Unfit| {
        let place = unfit.place(&folder.0).unwrap();
        (place.file, place.line, place.error.is_some())
    };
    let at = |file: &str, line: u32| (file.to_owned(), Some(line), false);
    write(
        "plugin.json",
        "{\n\"api\": 1,\n\"id\": \"A\",\n\"uses\": 1,\n\"script\": \"a.js\",\n\"look\": \"l.json\"}",
    );
    write(
        "l.json",
        "{\"colors\":\n{\"text\": 1},\n\"typeface\": \"a.ttf\"}",
    );
    assert_eq!(place(Unfit::BadManifest("uses")), at("plugin.json", 4));
    assert_eq!(place(Unfit::BadId), at("plugin.json", 3));
    assert_eq!(place(Unfit::OtherApi(2)), at("plugin.json", 2));
    assert_eq!(place(Unfit::BadScript), at("plugin.json", 5));
    assert_eq!(place(Unfit::Missing("a.js".into())), at("plugin.json", 5));
    assert_eq!(place(Unfit::Missing("a.ttf".into())), at("l.json", 3));
    assert_eq!(place(Unfit::BadLook("colors.text")), at("l.json", 2));
    // One that is not there at all has no line.
    assert_eq!(
        place(Unfit::BadManifest("by")),
        ("plugin.json".to_owned(), None, false)
    );
    assert_eq!(
        place(Unfit::BadName("a:b".into())),
        ("a:b".to_owned(), None, false)
    );
    assert_eq!(Unfit::TooLarge.place(&folder.0), None);
    write("l.json", "{\n\"colors\" 1}");
    assert_eq!(
        place(Unfit::BadLook("")),
        ("l.json".to_owned(), Some(2), true)
    );
    write("plugin.json", "{\n\n");
    assert_eq!(
        place(Unfit::BadManifest("")),
        ("plugin.json".to_owned(), Some(3), true)
    );
    // Without a look that can be found, the field that names it is the place.
    assert_eq!(place(Unfit::BadLook("")).0, "plugin.json");
}

#[test]
fn what_nobody_reads_in_a_package_is_named() {
    let folder = Folder::new(&[]);
    fs::create_dir_all(&folder.0).unwrap();
    let write = |name: &str, text: &str| fs::write(folder.0.join(name), text).unwrap();
    write(
        "plugin.json",
        r#"{"api": 1, "id": "abc", "name": "a", "about": "a", "version": "1", "by": "a", "license": "a",
        "script": "a.js", "look": "l.json", "licence": "b"}"#,
    );
    write("l.json", r#"{"color": {}}"#);
    write("a.js", &"/".repeat(2048));
    let packed = crate::Packed::from_folder(&folder.0).unwrap();
    let words: Vec<_> = packed
        .unknown
        .iter()
        .map(|one| (&*one.word, one.near))
        .collect();
    assert_eq!(
        words,
        [("licence", Some("license")), ("color", Some("colors"))]
    );
    let script = packed.used.last().unwrap();
    assert_eq!(
        (script.limit, script.used, script.most),
        (crate::script::Limit::Script, 2., 512.)
    );
}

/// Somebody can check a folder that they got from somebody else.
#[test]
fn a_reason_opens_nothing_outside_of_the_folder_and_says_nothing_hidden() {
    let folder = Folder::new(&[]);
    let inside = folder.0.join("inside");
    fs::create_dir_all(&inside).unwrap();
    fs::write(folder.0.join("secret.json"), "\n{\"text\": 1}").unwrap();
    let place = |look: &str| {
        let manifest = json!({"look": look}).to_string();
        fs::write(inside.join("plugin.json"), manifest).unwrap();
        crate::Place::in_file_of(&inside, "look", "text")
    };
    let outside = folder.0.join("secret.json");
    for look in ["../secret.json", outside.to_str().unwrap(), "a\u{1b}[2J"] {
        let place = place(look);
        // The place is where it is named.
        assert_eq!(
            (&*place.file, place.line),
            ("plugin.json", Some(1)),
            "{look}"
        );
    }
    let hidden = crate::Place::in_file_of(&inside, "look", "look");
    assert_eq!(hidden.file, "plugin.json");
    assert_eq!(place("a\u{202e}.json").file, "a.json");
    // One that is too large for a look is not read.
    fs::write(
        inside.join("l.json"),
        format!("{{\"text\": 1}}{}", " ".repeat(64 * 1024)),
    )
    .unwrap();
    assert_eq!(place("l.json").line, None);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&outside, inside.join("link.json")).unwrap();
        assert_eq!(place("link.json").line, None);
    }
}
