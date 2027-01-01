//! A look of somebody else on top of everything, and what is there again without it.

use std::collections::HashSet;

use gpui::{Rgba, TextRun, font, rgb};
use serde_json::{Value, json};

use super::{
    background::said,
    microphone::room,
    new_year::{eve, room_at},
    score::tunes,
    *,
};
use crate::{
    background,
    microphones::Permission,
    plugins::{
        Refusal,
        tests::{
            COLORS, colors_json,
            fonts::{boxes, curves},
            our_own, packed, png, wav,
        },
    },
    settings_page,
};

const WHOLE: Bounds<Pixels> = Bounds {
    origin: Point {
        x: px(0.),
        y: px(0.),
    },
    size: Size {
        width: px(960.),
        height: px(600.),
    },
};

fn bgr(color: Rgba) -> [u8; 3] {
    [color.b, color.g, color.r].map(|part| (part * 255.).round() as u8)
}

/// One of the colours of the look: background, surface, text, muted, accent.
fn of_look(place: usize) -> [u8; 3] {
    let color = u32::from_str_radix(&COLORS[place][1..], 16).unwrap();
    bgr(rgb(color))
}

fn colors_only() -> Vec<u8> {
    packed(&json!({"colors": colors_json(COLORS)}), &[])
}

impl Party {
    pub(super) fn plugins(&mut self) -> Entity<Plugins> {
        let window = self.window.clone();
        self.cx.read(|cx| window.read(cx).plugins.clone())
    }

    fn wait_for_look(&mut self) {
        let plugins = self.plugins();
        self.wait_until(|party| party.cx.read(|cx| !plugins.read(cx).is_busy()));
    }

    /// Adds the package, and gives why it is not on.
    fn add_look(&mut self, package: &[u8]) -> Option<Refusal> {
        let file = self.folder.0.join("some.qaraoke");
        fs::write(&file, package).unwrap();
        let plugins = self.plugins();
        self.cx
            .update(|_, cx| plugins.update(cx, |plugins, cx| plugins.look_at(file, cx)));
        self.wait_for_look();
        self.cx.update(|_, cx| plugins.update(cx, Plugins::accept));
        self.wait_for_look();
        self.cx.read(|cx| plugins.read(cx).refusal().cloned())
    }

    fn put_on(&mut self, package: &[u8]) {
        assert_eq!(self.add_look(package), None);
        assert!(self.has_look());
    }

    fn turn_look_off(&mut self) {
        let plugins = self.plugins();
        let hash = self.setting("look").unwrap();
        self.cx.update(|_, cx| {
            plugins.update(cx, |plugins, cx| plugins.set_on(&hash, false, cx));
        });
        self.cx.run_until_parked();
    }

    fn has_look(&mut self) -> bool {
        let plugins = self.plugins();
        self.cx.read(|cx| plugins.read(cx).has_look())
    }

    pub(super) fn setting(&mut self, name: &str) -> Option<String> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let host = window.read(cx).host.read(cx);
            host.setting(name).map(str::to_owned)
        })
    }

    fn place_of(&mut self, name: &'static str) -> Bounds<Pixels> {
        self.cx
            .debug_bounds(name)
            .unwrap_or_else(|| panic!("there is no {name}"))
    }
}

/// Sees the text or the accent of the look, its background, and nothing of the theme below.
#[track_caller]
fn check_colors(shown: &Picture, screen: &str) {
    // Once over the picture, and most pixels are like the one before them.
    let mut pixels = shown.image.pixels().to_vec();
    pixels.dedup();
    let colors: HashSet<_> = pixels.iter().map(|it| [it[0], it[1], it[2]]).collect();
    assert!(colors.contains(&of_look(0)), "no background on {screen}");
    let is_bright = [2, 4].iter().any(|place| colors.contains(&of_look(*place)));
    assert!(is_bright, "nothing bright on {screen}");
    for ours in [ACCENT, DANGER, TEXT, MUTED, SURFACE, BACKGROUND] {
        assert!(!colors.contains(&ours), "{ours:x?} on {screen}");
    }
}

fn television(party: &mut Party, screen: &mut OffScreenApp) -> Picture {
    party.cx.run_until_parked();
    let window = party.second().unwrap();
    let image = screen.capture_screenshot(window).expect("a picture");
    // As large as it is, in the units of the other one.
    let scale = image.size().width.0 as f32 / 960.;
    Picture { image, scale }
}

#[test]
fn a_look_is_on_every_screen() {
    let (mut party, mut screen) = drawn_party_in(four_songs(), room_at(eve("22:00:00")));
    party.use_sound_font();
    party.add_folder();
    party.put_on(&colors_only());
    let mut check = |party: &mut Party, name: &str| {
        check_colors(&picture(party, &mut screen), name);
    };
    check(&mut party, "the picker");
    party.press(&command(","));
    check(&mut party, "the settings");
    party.press("escape");
    party.sing("Moon");
    check(&mut party, "the stage");
    party.end_song_before(&["Star"]);
    assert!(party.sees_break());
    check(&mut party, "the break");
    party.press("enter");
    party.wait_for("Star");
    party.press(&command("right"));
    party.press(&summary::key_for_it());
    check(&mut party, "the summary");
    party.press("escape");
    party.cx.advance_clock(Duration::from_secs(61));
    assert!(party.is_idle());
    check(&mut party, "the idle screen");
    party.set_time(eve("23:59:51"));
    assert!(party.is_held());
    check(&mut party, "the countdown");
    party.set_time("2027-01-01T00:00:02[Asia/Bangkok]".parse().unwrap());
    check(&mut party, "the greeting");
}

#[test]
fn a_look_is_on_the_score() {
    let (mut party, mut screen) = drawn_party_in(tunes(), room(Permission::Given));
    party.use_sound_font();
    party.add_folder();
    party.choose_microphone("Mic");
    party.press("escape");
    party.put_on(&colors_only());
    party.sing_along("Tune", Some(261.63));
    assert!(party.score_page().is_some());
    check_colors(&picture(&mut party, &mut screen), "the score");
}

#[test]
fn a_look_is_on_the_television_too() {
    let (mut party, mut screen) = drawn_party(two_songs());
    party.use_sound_font();
    party.add_folder();
    party.move_to_tv();
    party.sing("Moon");
    party.put_on(&colors_only());
    check_colors(
        &television(&mut party, &mut screen),
        "the stage of the television",
    );
    check_colors(&picture(&mut party, &mut screen), "the picker beside it");
    party.turn_look_off();
    let shown = television(&mut party, &mut screen);
    assert_eq!(shown.count(WHOLE, of_look(0)), 0);
    assert!(shown.count(WHOLE, BACKGROUND) > 0);
}

/// What somebody chose before: a theme and a picture, or the one that moves.
fn with_choices(moves: bool) -> (Party, OffScreenApp) {
    let folder = two_songs();
    let red = folder.picture("red.png", [255, 0, 0]);
    let (mut party, screen) = drawn_party(folder);
    party.use_sound_font();
    party.add_folder();
    party.choose_picture(red);
    if moves {
        party.press("right");
    }
    party.select_setting("กลางคืน");
    party.press("right escape");
    party.sing("Moon");
    party.press("space");
    party.play(ms(500));
    (party, screen)
}

/// The colour of the first pixel, where the picture is and no text.
fn first_pixel(party: &mut Party, screen: &mut OffScreenApp) -> [u8; 3] {
    let picture = picture(party, screen);
    let [blue, green, red, _] = picture.image.pixels()[0];
    [blue, green, red]
}

fn is_green([blue, green, red]: [u8; 3]) -> bool {
    green > 20 && blue < 5 && red < 5
}

#[test]
fn without_the_look_everything_is_as_it_was_chosen() {
    let look = json!({"colors": colors_json(COLORS), "background": "green.png"});
    let package = packed(&look, &[("green.png", &png([0, 255, 0]))]);
    for moves in [false, true] {
        let (mut party, mut screen) = with_choices(moves);
        let settings =
            |party: &mut Party| [THEME, settings_page::BACKGROUND].map(|name| party.setting(name));
        let before = (
            settings(&mut party),
            fs::read(party.folder.kept_picture()).unwrap(),
        );
        let shown = |party: &mut Party, screen: &mut OffScreenApp| {
            picture(party, screen).image.pixels().to_vec()
        };
        let pixels = shown(&mut party, &mut screen);
        party.put_on(&package);
        assert!(is_green(first_pixel(&mut party, &mut screen)), "{moves}");
        assert_ne!(shown(&mut party, &mut screen), pixels);
        let now = (
            settings(&mut party),
            fs::read(party.folder.kept_picture()).unwrap(),
        );
        assert_eq!(now, before, "the look writes nothing of it");
        party.turn_look_off();
        assert!(!party.has_look());
        assert!(shown(&mut party, &mut screen) == pixels, "{moves}");
        let now = (
            settings(&mut party),
            fs::read(party.folder.kept_picture()).unwrap(),
        );
        assert_eq!(now, before);
    }
}

#[test]
fn after_an_end_by_force_the_look_is_there_and_goes_like_before() {
    let (mut party, screen) = with_choices(false);
    party.put_on(&colors_only());
    let theme = party.setting(THEME);
    assert_eq!(theme.as_deref(), Some("sea"));
    // What is on the disk now is all that another start has. The first app never ended.
    let copy = Folder::new();
    fn copy_all(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap().map(Result::unwrap) {
            let to = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy_all(&entry.path(), &to);
            } else {
                fs::copy(entry.path(), to).unwrap();
            }
        }
    }
    let hash = party.setting("look");
    let data = party.folder.0.join("data");
    // The library has its file for itself, so only the copy can be opened.
    let is_saved = |_: &mut Party| {
        copy_all(&data, &copy.0.join("data"));
        let database = rusqlite::Connection::open(copy.0.join("data/library.db")).unwrap();
        let look = "SELECT value FROM settings WHERE name = 'look'";
        let look = database.query_row(look, [], |row| row.get::<_, String>(0));
        look.ok() == hash
    };
    party.wait_until(is_saved);
    drop((party, screen));

    let (mut party, mut screen) = drawn_party(copy);
    party.wait_for_look();
    party.wait_for_picture();
    assert!(party.has_look());
    check_colors(&picture(&mut party, &mut screen), "the picker");
    party.turn_look_off();
    let shown = picture(&mut party, &mut screen);
    assert!(shown.count(WHOLE, bgr(Theme::Sea.colors().background)) > 0);
    assert!(party.has_picture());
    drop(screen);
    drop_party(party, |folder| {
        let mut party = Party::new(folder);
        party.wait_for_look();
        assert!(!party.has_look(), "it stays off");
    });
}

#[test]
fn the_settings_change_the_theme_below_the_look() {
    let mut party = Party::new(two_songs());
    party.put_on(&colors_only());
    party.select_setting("กลางคืน");
    party.press("right");
    assert_eq!(party.selected_setting().as_deref(), Some("ทะเล"));
    let colors = |party: &mut Party| party.cx.read(theme::colors);
    assert_eq!(bgr(colors(&mut party).accent), of_look(4));
    party.turn_look_off();
    assert_eq!(colors(&mut party), Theme::Sea.colors());
}

#[test]
fn a_look_that_does_not_fit_changes_nothing() {
    let mut party = Party::new(two_songs());
    let refused = |refusal| Some(Refusal::Background(refusal));
    let broken = packed(
        &json!({"colors": colors_json(COLORS), "background": "a.png"}),
        &[("a.png", b"no picture")],
    );
    assert_eq!(
        party.add_look(&broken),
        refused(background::Refusal::Broken)
    );
    assert!(!party.has_look());
    assert_eq!(party.cx.read(theme::colors), Theme::Night.colors());
    assert!(!party.folder.0.join("data/plugins").exists());

    // The one from before stays, and is told apart from the other.
    party.put_on(&colors_only());
    assert_eq!(
        party.add_look(&broken),
        refused(background::Refusal::Broken)
    );
    assert!(party.has_look());
    assert_eq!(bgr(party.cx.read(theme::colors).accent), of_look(4));
    // It is not told in the settings of the picture.
    assert_ne!(party.settings_said(), said(background::Refusal::Broken));
}

#[test]
fn a_copy_that_was_changed_is_not_turned_on() {
    let mut party = Party::new(two_songs());
    party.put_on(&colors_only());
    let hash = party.setting("look").unwrap();
    let copy = party
        .folder
        .0
        .join("data/plugins")
        .join(format!("{hash}.qaraoke"));
    assert_eq!(fs::read(&copy).unwrap(), colors_only());
    fs::write(&copy, packed(&json!({}), &[])).unwrap();
    drop_party(party, |folder| {
        let mut party = Party::new(folder);
        party.wait_for_look();
        assert!(!party.has_look());
        let plugins = party.plugins();
        let refusal = party.cx.read(|cx| plugins.read(cx).refusal().cloned());
        assert_eq!(refusal, Some(Refusal::Damaged));
    });
}

#[test]
fn a_copy_that_cannot_be_kept_is_told() {
    let mut party = Party::new(two_songs());
    // A file is where the folder should be.
    fs::write(party.folder.0.join("data/plugins"), "").unwrap();
    assert_eq!(party.add_look(&colors_only()), Some(Refusal::NotSaved));
    assert!(!party.has_look());
}

/// Turns the look on again, does this while it is opening, and gives whether it shows and what is kept about it.
fn while_opening(
    party: &mut Party,
    act: fn(&mut Plugins, &str, &mut Context<Plugins>),
) -> (bool, String) {
    let hash = party.setting("look").unwrap();
    party.turn_look_off();
    let plugins = party.plugins();
    party.cx.update(|_, cx| {
        plugins.update(cx, |plugins, cx| {
            plugins.set_on(&hash, true, cx);
            assert!(plugins.is_busy());
            act(plugins, &hash, cx);
        });
    });
    party.wait_for_look();
    (party.has_look(), party.setting("look").unwrap())
}

#[test]
fn what_somebody_does_meanwhile_wins_over_a_look_that_is_on_its_way() {
    let mut party = Party::new(two_songs());
    party.put_on(&colors_only());
    let hash = party.setting("look").unwrap();
    // All are off, and this one comes with the others.
    let off = while_opening(&mut party, |plugins, _, cx| {
        assert_eq!(plugins.toggle_all(cx).ok(), Some(true));
    });
    assert_eq!(off, (false, hash));
    let plugins = party.plugins();
    let _ = party
        .cx
        .update(|_, cx| plugins.update(cx, |plugins, cx| plugins.toggle_all(cx)));
    party.wait_for_look();
    assert!(party.has_look());
    let gone = while_opening(&mut party, |plugins, hash, cx| plugins.remove(hash, cx));
    assert_eq!(gone, (false, String::new()));
}

/// How strong the picture behind the texts is, when the texts are darker than those of our themes.
#[test]
fn a_picture_is_dark_enough_for_the_texts_of_the_look() {
    let mut colors = COLORS;
    (colors[0], colors[1], colors[3]) = ("#000000", "#000000", "#868686");
    let look = json!({"colors": colors_json(colors), "background": "white.png"});
    let package = packed(&look, &[("white.png", &png([255; 3]))]);
    let (mut party, mut screen) = drawn_party(two_songs());
    party.use_sound_font();
    party.add_folder();
    party.sing("Moon");
    party.put_on(&package);
    let [blue, green, red] =
        first_pixel(&mut party, &mut screen).map(|part| f32::from(part) / 255.);
    let behind = Rgba {
        r: red,
        g: green,
        b: blue,
        a: 1.,
    };
    assert!(red > 0.05, "the picture is still there: {red}");
    let contrast = theme::contrast(rgb(0x868686), behind);
    assert!(contrast >= 4.5, "{contrast}");
}

/// The width of a text in the font that every text has now.
fn width(party: &mut Party, text: &str) -> Pixels {
    let text = text.to_owned();
    party.cx.update(|window, cx| {
        let run = TextRun {
            len: text.len(),
            font: theme::text_font(cx),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = window
            .text_system()
            .shape_line(text.into(), px(100.), &[run], None);
        line.width()
    })
}

#[test]
fn a_typeface_has_its_own_letters_and_ours_for_thai() {
    let (mut party, mut screen) = drawn_party_in(two_songs(), room_at(eve("22:00:00")));
    party.use_sound_font();
    party.add_folder();
    let texts = ["iii", "ที่นี่น้ำ", "iii ที่นี่"];
    let ours = texts.map(|text| width(&mut party, text));
    let before = picture(&mut party, &mut screen);
    let look = json!({"typeface": "boxes.ttf"});
    party.put_on(&packed(&look, &[("boxes.ttf", &boxes())]));
    let fallbacks = party.cx.read(theme::text_font).fallbacks.unwrap();
    assert_eq!(fallbacks.fallback_list(), [theme::FONT]);
    let theirs = texts.map(|text| width(&mut party, text));
    assert!(theirs[0] > ours[0] * 1.5, "{ours:?} {theirs:?}");
    assert!((theirs[1] - ours[1]).abs() < px(0.5), "{ours:?} {theirs:?}");
    assert!(theirs[2] > ours[2] + px(20.), "{ours:?} {theirs:?}");
    let shown = picture(&mut party, &mut screen);
    assert!(shown.image.pixels() != before.image.pixels());
    // The large number of the countdown has it too.
    party.press("escape");
    party.press(&command("t"));
    let numbers =
        |party: &mut Party, screen: &mut OffScreenApp| picture(party, screen).count(WHOLE, ACCENT);
    let theirs_drawn = numbers(&mut party, &mut screen);
    party.press(&command("t"));
    // Again, with the font that is there already.
    party.turn_look_off();
    assert_eq!(texts.map(|text| width(&mut party, text)), ours);
    party.press(&command("t"));
    let ours_drawn = numbers(&mut party, &mut screen);
    party.press(&command("t"));
    assert!(ours_drawn > 0 && theirs_drawn > 0 && ours_drawn != theirs_drawn);
    party.put_on(&packed(&look, &[("boxes.ttf", &boxes())]));
    assert_eq!(texts.map(|text| width(&mut party, text)), theirs);
}

/// Without a width, nobody would see any text.
#[test]
fn a_typeface_that_the_system_cannot_measure_is_refused() {
    let mut party = Party::new(two_songs());
    let look = json!({"typeface": "curves.otf"});
    let refusal = party.add_look(&packed(&look, &[("curves.otf", &curves())]));
    // Only Windows takes this font without reading it.
    assert_eq!(refusal, cfg!(windows).then_some(Refusal::Typeface));
    assert_eq!(party.has_look(), !cfg!(windows));
}

#[test]
fn lyrics_that_are_on_get_the_new_typeface_at_once() {
    let (mut party, mut screen) = drawn_party(two_songs());
    party.use_sound_font();
    party.add_folder();
    party.sing("Moon");
    picture(&mut party, &mut screen);
    let look = json!({"typeface": "boxes.ttf"});
    party.put_on(&packed(&look, &[("boxes.ttf", &boxes())]));
    picture(&mut party, &mut screen);
    let window = party.window.clone();
    let font = party.cx.read(|cx| {
        let stage = window.read(cx).stage.clone().unwrap();
        stage.read(cx).shaped_with()
    });
    let family = font.map(|font| font.family.to_string());
    assert!(
        family.as_ref().is_some_and(|it| it.starts_with("Qaraoke-")),
        "{family:?}"
    );
}

/// 60 of the widest letters, without a space to break at, and with some.
fn long_words() -> [String; 3] {
    [
        "W".repeat(60),
        "WWWWWWWWW ".repeat(6).trim_end().to_owned(),
        "ฌ".repeat(60),
    ]
}

#[test]
fn no_word_is_cut_off_in_the_smallest_window() {
    for (words, typeface) in long_words().into_iter().zip([true, false, false]) {
        let names = ["next_song", "idle", "summary", "new_year"];
        let words: serde_json::Map<_, _> = names
            .map(|name| (name.to_owned(), Value::from(words.clone())))
            .into_iter()
            .collect();
        let mut look = json!({"words": words});
        if typeface {
            look["typeface"] = json!("boxes.ttf");
        }
        let (mut party, mut screen) = drawn_party_in(four_songs(), room_at(eve("22:00:00")));
        party.use_sound_font();
        party.add_folder();
        party.put_on(&packed(&look, &[("boxes.ttf", &boxes())]));

        party.sing("Moon");
        party.end_song_before(&["Star"]);
        assert!(party.sees_break());
        let mut room = |party: &mut Party, name| {
            picture(party, &mut screen);
            let part = party.place_of(name);
            assert!(
                WHOLE.contains(&part.origin)
                    && part.right() <= px(960.)
                    && part.bottom() <= px(600.),
                "{name}: {part:?}"
            );
            part
        };
        let next = room(&mut party, "next song");
        assert!(next.bottom() <= room(&mut party, "next title").top());
        room(&mut party, "seconds left");

        party.press("enter");
        party.wait_for("Star");
        party.press(&command("right"));
        party.cx.advance_clock(Duration::from_secs(61));
        assert!(party.is_idle());
        // It goes to every side in this time.
        for _ in 0..12 {
            party.cx.advance_clock(Duration::from_secs(35));
            room(&mut party, "idle");
            assert!(room(&mut party, "invitation").size.width <= px(960. * 0.7 + 1.));
        }
        party.set_time("2027-01-01T00:00:02[Asia/Bangkok]".parse().unwrap());
        assert!(room(&mut party, "greeting").size.width <= px(960. * 0.9 + 1.));
    }
}

#[test]
fn a_short_sentence_is_as_large_as_ours() {
    let (mut party, mut screen) = drawn_party_in(four_songs(), room_at(eve("22:00:00")));
    party.use_sound_font();
    party.add_folder();
    party.put_on(&packed(
        &json!({"words": {"idle": "Hi", "new_year": "Hi"}}),
        &[],
    ));
    party.sing("Moon");
    party.press(&command("right"));
    party.cx.advance_clock(Duration::from_secs(61));
    assert!(party.is_idle());
    let mut height = |party: &mut Party, name| {
        picture(party, &mut screen);
        party.place_of(name).size.height
    };
    assert!(height(&mut party, "invitation") < px(60.));
    party.set_time("2027-01-01T00:00:02[Asia/Bangkok]".parse().unwrap());
    // As high as the window allows, and then as wide as a narrow one does.
    for (window, text) in [((960., 600.), 0.16 * 600.), ((480., 900.), 0.115 * 480.)] {
        party.cx.simulate_resize(size(px(window.0), px(window.1)));
        let greeting = height(&mut party, "greeting") / px(theme::LINE_HEIGHT);
        assert!((text * 0.85..=text + 1.).contains(&greeting), "{greeting}");
    }
}

#[test]
fn words_are_those_of_the_look_in_both_languages() {
    let mut party = Party::new(two_songs());
    let said = |party: &mut Party| {
        party
            .cx
            .read(|cx| words::CHANGEABLE.map(|(_, text)| words::said(text, cx)))
    };
    let ours = said(&mut party);
    let look = json!({"words": {"next_song": {"th": "ต่อไป", "en": "Up next"}, "idle": "Hello"}});
    party.put_on(&packed(&look, &[]));
    assert_eq!(said(&mut party), ["ต่อไป", "Hello", &ours[2], &ours[3]]);
    party.cx.update(|_, cx| Language::English.show(cx));
    assert_eq!(said(&mut party)[0], "Up next");
    party.cx.update(|_, cx| Language::Thai.show(cx));
    party.turn_look_off();
    assert_eq!(said(&mut party), ours);
}

/// The average of what is heard, which only the sounds of these tests move away from zero.
fn lean(party: &mut Party, time: Duration) -> f32 {
    let heard = party.listen(time);
    heard.iter().sum::<f32>() / heard.len() as f32
}

fn with_sounds() -> Vec<u8> {
    let look = json!({"sounds": {"start": "start.wav", "end": "end.wav", "countdown": "ten.wav"}});
    let sounds = [
        ("start.wav", wav(500, 0.004)),
        ("end.wav", wav(500, -0.004)),
        ("ten.wav", wav(9_900, 0.008)),
    ];
    let sounds = sounds.each_ref().map(|(name, file)| (*name, &file[..]));
    packed(&look, &sounds)
}

#[test]
fn a_song_has_a_sound_at_its_start_and_at_its_end() {
    let folder = Folder::new();
    folder.add_song("Moon", "Somchai", 3000);
    folder.add_song("Star", "", 60_000);
    let mut party = Party::new(folder);
    party.put_on(&with_sounds());
    party.sing("Moon");
    assert!(lean(&mut party, ms(400)) > 0.002);
    party.play(ms(300));
    assert!(lean(&mut party, ms(500)).abs() < 0.0005);
    while party.song_on().is_some() {
        party.play(ms(50));
    }
    assert!(lean(&mut party, ms(300)) < -0.002);
    // A song that somebody skips has no end.
    party.sing("Star");
    party.play(ms(1000));
    party.press(&command("right"));
    assert!(lean(&mut party, ms(300)).abs() < 0.0005);
    // Without the look there is no sound either, also in the middle of one.
    party.sing("Star");
    assert!(lean(&mut party, ms(100)) > 0.002);
    party.turn_look_off();
    party.play(ms(50));
    assert!(lean(&mut party, ms(200)).abs() < 0.0005);
}

#[test]
fn the_countdown_has_one_sound_that_ends_with_a_try() {
    let mut party = Party::start(two_songs(), None, room_at(eve("22:00:00")));
    party.use_sound_font();
    party.add_folder();
    party.put_on(&with_sounds());
    // A speaker opens with the instruments, and the sound needs no song.
    party.play(ms(500));
    assert_eq!(lean(&mut party, ms(200)), 0.);
    party.press(&command("t"));
    party.play(ms(200));
    assert!(lean(&mut party, ms(5000)) > 0.005);
    party.press(&command("t"));
    party.play(ms(50));
    assert_eq!(lean(&mut party, ms(200)), 0.);
    // All ten seconds, once.
    party.press(&command("t"));
    party.play(ms(9500));
    assert!(lean(&mut party, ms(200)) > 0.005);
    party.play(ms(1000));
    assert!(party.is_held(), "the greeting is there");
    assert_eq!(lean(&mut party, ms(1000)), 0.);
}

#[test]
fn our_own_look_goes_on_and_off() {
    let mut party = Party::new(two_songs());
    party.put_on(&our_own());
    let plugins = party.plugins();
    let id = party.cx.read(|cx| {
        plugins.read(cx).added()[0]
            .package()
            .map(|about| about.id.clone())
    });
    assert_eq!(id.as_deref(), Some("temple-fair"));
    party.turn_look_off();
    assert_eq!(party.cx.read(theme::text_font), font(theme::FONT));
}
