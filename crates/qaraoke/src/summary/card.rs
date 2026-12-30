//! What the summary says, as one drawing. The page shows it and the picture is made from it, so nothing can be
//! in the picture that nobody saw.

use std::{io::Cursor, sync::Arc};

use gpui::{App, DevicePixels, RenderImage, Rgba, SvgRenderer, SvgSize, SvgTextFont, size};
use image::{ImageFormat, RgbaImage};
use jiff::civil::Date;
use qaraoke_library::Night;
use qaraoke_plugins::Typeface;
use unicode_segmentation::UnicodeSegmentation;

use crate::{
    host::Host,
    language::Language,
    theme::{self, Colors},
    words,
};

/// The picture in pixels, which are the units of the drawing too. It is as large as most televisions.
const WIDTH: i32 = 1920;
const HEIGHT: i32 = 1080;

/// The size of the text, large enough to be read from a sofa.
const TITLE: f32 = 72.;
const SMALL: f32 = 48.;
const NAME: f32 = 76.;
const NUMBER: f32 = 250.;
const UNIT: f32 = 90.;

/// How wide a name or a title can be, so that there is room for what stands next to it.
const NAME_WIDTH: f32 = 940.;

/// The same for a name next to its score.
const SCORED_WIDTH: f32 = 330.;

/// How wide a line of scores can be.
const LINE_WIDTH: f32 = 1700.;

/// The feet of the lines for the scores.
const SCORE_FEET: [f32; 3] = [915., 975., 1035.];

/// Everything above the scores is this much smaller, to make room for them.
const BESIDE_SCORES: f32 = 0.82;

/// More letters than fit in that width, however narrow they are.
const MOST_LETTERS: usize = 200;

/// Between two texts of one line.
const GAP: f32 = 32.;

/// What is known about a night.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    colors: Colors,
    typeface: Option<Arc<Typeface>>,
    /// Its heading.
    title: String,
    language: Language,
    day: Date,
    songs: usize,
    seconds: u64,
    singer: Option<(String, usize)>,
    song: Option<TopSong>,
    /// The best one of each singer, the highest first.
    scores: Vec<(String, u8)>,
}

#[derive(Clone, Debug, PartialEq)]
struct TopSong {
    title: String,
    artist: Option<String>,
    times: usize,
}

/// A piece of text in a line.
struct Part {
    text: String,
    size: f32,
    color: Rgba,
    /// To the piece before it, when there is one.
    gap: f32,
}

impl Card {
    /// The last night in the history, or `None` when there is none.
    pub fn new(host: &Host, cx: &App) -> Option<Self> {
        let night = host.night()?;
        let top_singer = night.top_singer();
        let song = night.top_song().map(|(path, times)| TopSong {
            title: host.title(path),
            artist: host.song(path).and_then(|song| song.artist.clone()),
            times,
        });
        Some(Self {
            colors: theme::colors(cx),
            typeface: theme::typeface(cx),
            title: words::said(words::SUMMARY, cx),
            language: Language::current(cx),
            day: host.day_of(night.began()?),
            songs: night.songs(),
            seconds: night.seconds(),
            singer: top_singer.map(|(name, songs)| (name.to_owned(), songs)),
            song,
            scores: best_scores(night),
        })
    }

    /// For the name of the file.
    pub fn day(&self) -> Date {
        self.day
    }

    /// Each line with the place of its foot.
    fn lines(&self, svg: &SvgRenderer) -> Vec<(f32, Vec<Part>)> {
        let mut lines = vec![
            (150., vec![self.heading(svg)]),
            (
                225.,
                vec![self.muted(words::date(self.day).of(self.language))],
            ),
        ];
        lines.extend([470., 735.].into_iter().zip(self.numbers()));
        lines.extend([865., 965., 1030.].into_iter().zip(self.names(svg)));
        if self.scores.is_empty() {
            return lines;
        }
        for (foot, parts) in &mut lines {
            *foot *= BESIDE_SCORES;
            for part in parts {
                part.size *= BESIDE_SCORES;
                part.gap *= BESIDE_SCORES;
            }
        }
        lines.extend(SCORE_FEET.into_iter().zip(self.score_lines(svg)));
        lines
    }

    fn numbers(&self) -> Vec<Vec<Part>> {
        let unit = |unit: words::Text| *unit.of(self.language);
        let songs = self.number(self.songs as u64, unit(words::songs_unit(self.songs)));
        let time = words::hours_and_minutes(self.seconds).into_iter();
        let time: Vec<_> = time
            .flat_map(|(number, name)| self.number(number, unit(name)))
            .collect();
        // Nobody knows how long the songs from before an update were sung.
        let time = (self.seconds > 0).then_some(time);
        std::iter::once(songs).chain(time).collect()
    }

    fn number(&self, number: u64, unit: &str) -> Vec<Part> {
        let colors = self.colors;
        vec![
            Part::new(number.to_string(), NUMBER, colors.accent).after(GAP),
            Part::new(unit, UNIT, colors.text).after(GAP),
        ]
    }

    /// At most three lines: who sang the most, and the song that was sung the most with its artist.
    fn names(&self, svg: &SvgRenderer) -> Vec<Vec<Part>> {
        let said = |text: words::Text<String>| text.of(self.language).clone();
        let line = |heading: words::Text, name: &str, color, count: String| {
            vec![
                self.muted(heading.of(self.language)),
                Part::new(fit(name, NAME, NAME_WIDTH, self.fonts(), svg), NAME, color).after(GAP),
                self.muted(&count).after(GAP),
            ]
        };
        let colors = self.colors;
        let mut lines = Vec::new();
        if let Some((name, songs)) = &self.singer {
            let count = said(words::songs(*songs));
            lines.push(line(words::TOP_SINGER, name, colors.accent, count));
        }
        if let Some(song) = &self.song {
            let count = said(words::times(song.times));
            lines.push(line(words::TOP_SONG, &song.title, colors.text, count));
            let artist = song.artist.as_ref();
            lines.extend(
                artist.map(|artist| {
                    vec![self.muted(&fit(artist, NAME, NAME_WIDTH, self.fonts(), svg))]
                }),
            );
        }
        lines
    }

    /// As many lines as the scores need. More singers than there is room for are the ones with the lowest scores.
    fn score_lines(&self, svg: &SvgRenderer) -> Vec<Vec<Part>> {
        let colors = self.colors;
        let mut line = vec![self.muted(words::BEST_SCORES.of(self.language))];
        let mut lines = Vec::new();
        for (name, score) in &self.scores {
            let name = fit(name, SMALL, SCORED_WIDTH, self.fonts(), svg);
            let entry = [
                Part::new(name, SMALL, colors.text).after(GAP * 1.5),
                Part::new(score.to_string(), SMALL, colors.accent).after(GAP / 2.),
            ];
            let width: f32 = line
                .iter()
                .chain(&entry)
                .map(|part| part.width(self.fonts(), svg))
                .sum();
            // untested: no name is exactly as wide as the room for it
            if width > LINE_WIDTH {
                lines.push(std::mem::take(&mut line));
            }
            line.extend(entry);
        }
        lines.push(line);
        lines
    }

    /// A look can have a longer one, which gets smaller then.
    fn heading(&self, svg: &SvgRenderer) -> Part {
        let mut heading = Part::new(&self.title, TITLE, self.colors.text);
        let width = heading.width(self.fonts(), svg);
        heading.size *= (LINE_WIDTH / width).min(1.);
        heading
    }

    fn fonts(&self) -> Fonts<'_> {
        Fonts(self.typeface.as_deref())
    }

    fn muted(&self, text: &str) -> Part {
        Part::new(text, SMALL, self.colors.muted)
    }

    pub fn draw(&self, svg: SvgRenderer) -> Drawing {
        let background = hex(self.colors.background);
        let mut source = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}" text-anchor="middle"><rect width="100%" height="100%" fill="{background}"/>"#,
        );
        for (foot, parts) in self.lines(&svg) {
            source.push_str(&format!(r#"<text x="{}" y="{foot}">"#, WIDTH / 2));
            for (place, part) in parts.iter().enumerate() {
                part.write(place == 0, self.fonts(), &mut source);
            }
            source.push_str("</text>");
        }
        source.push_str("</svg>");
        Drawing { source, svg }
    }

    /// Every line of it as it is read.
    #[cfg(test)]
    pub fn texts(&self, svg: &SvgRenderer) -> Vec<String> {
        let lines = self.lines(svg).into_iter();
        let text = |parts: Vec<Part>| {
            let parts = parts.into_iter().map(|part| part.text);
            parts.collect::<Vec<_>>().join(" ")
        };
        lines.map(|(_, parts)| text(parts)).collect()
    }
}

impl Part {
    fn new(text: impl Into<String>, size: f32, color: Rgba) -> Self {
        Self {
            text: text.into(),
            size,
            color,
            gap: 0.,
        }
    }

    fn after(self, gap: f32) -> Self {
        Self { gap, ..self }
    }

    /// With the gap before it.
    fn width(&self, fonts: Fonts, svg: &SvgRenderer) -> f32 {
        self.gap + fonts.width(&self.text, self.size, svg).unwrap_or_default()
    }

    fn write(&self, is_first: bool, fonts: Fonts, source: &mut String) {
        let gap = if is_first { 0. } else { self.gap };
        let (size, color) = (self.size, hex(self.color));
        source.push_str(&format!(
            r#"<tspan font-size="{size}" dx="{gap}" fill="{color}">"#
        ));
        for (family, text) in fonts.runs(&self.text) {
            let text = escaped(text);
            source.push_str(&format!(r#"<tspan font-family="{family}">{text}</tspan>"#));
        }
        source.push_str("</tspan>");
    }
}

fn hex(color: Rgba) -> String {
    format!("#{:06x}", u32::from(color) >> 8)
}

/// A title can have anything in it, also what would end the drawing.
fn escaped(text: &str) -> String {
    let mut escaped = String::new();
    for letter in text.chars() {
        match letter {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            // XML has no way to write these.
            '\u{fffe}' | '\u{ffff}' => {}
            letter if letter.is_control() => {}
            letter => escaped.push(letter),
        }
    }
    escaped
}

fn best_scores(night: &Night) -> Vec<(String, u8)> {
    let best = night.best_scores().into_iter();
    best.map(|(name, score)| (name.to_owned(), score)).collect()
}

/// The typeface of the look that is on, and ours. A drawing takes any font of the system for a letter that its own does not
/// have, so each piece of a text names the one that has its letters.
#[derive(Clone, Copy)]
struct Fonts<'a>(Option<&'a Typeface>);

impl<'a> Fonts<'a> {
    fn runs<'t>(self, text: &'t str) -> Vec<(&'a str, &'t str)> {
        let family = |letter| match self.0 {
            Some(typeface) if typeface.has(letter) => typeface.family(),
            _ => theme::FONT,
        };
        let mut runs: Vec<(&str, &str)> = Vec::new();
        let mut start = 0;
        for (at, letter) in text.char_indices() {
            let (family, end) = (family(letter), at + letter.len_utf8());
            match runs.last_mut() {
                Some((last, run)) if *last == family => *run = &text[start..end],
                _ => {
                    start = at;
                    runs.push((family, &text[at..end]));
                }
            }
        }
        runs
    }

    fn width(self, text: &str, size: f32, svg: &SvgRenderer) -> Option<f32> {
        let width = |(family, text)| {
            let font = SvgTextFont {
                family,
                size,
                weight: "400",
                style: "normal",
            };
            svg.measure_text_width(text, &font).ok()
        };
        self.runs(text).into_iter().map(width).sum()
    }
}

/// The name, or as much of its start as there is room for.
fn fit(name: &str, size: f32, room: f32, fonts: Fonts, svg: &SvgRenderer) -> String {
    let fits = |text: &str| {
        fonts
            .width(text, size, svg)
            .is_some_and(|width| width <= room)
    };
    // Between whole letters, so that no mark loses the one it belongs to.
    let mut ends = name
        .grapheme_indices(true)
        .map(|(at, letter)| at + letter.len());
    let ends: Vec<_> = ends.by_ref().take(MOST_LETTERS).collect();
    if ends.last().is_none_or(|end| *end == name.len()) && fits(name) {
        return name.to_owned();
    }
    let cut = |end: usize| format!("{}…", name[..end].trim_end());
    let fitting = ends.partition_point(|end| fits(&cut(*end)));
    let end = fitting.checked_sub(1).map_or(0, |last| ends[last]);
    cut(end)
}

/// An SVG, and what turns it into pixels.
pub struct Drawing {
    source: String,
    svg: SvgRenderer,
}

impl Drawing {
    /// For a window, which draws it again at the size that it has there.
    pub fn for_display(&self) -> Option<Arc<RenderImage>> {
        // Nobody sees the pixels that this makes, so they are few.
        const SCALE: f32 = 0.05;
        let image = self.svg.render_single_frame(self.source.as_bytes(), SCALE);
        image.ok()
    }

    /// A file for other people. It has nothing in it but the pixels.
    pub fn png(&self) -> Option<Vec<u8>> {
        let drawing = self.svg.parse_svg(self.source.as_bytes()).ok()?;
        let whole = SvgSize::ExactSize(size(DevicePixels(WIDTH), DevicePixels(HEIGHT)));
        let image = self.svg.render_parsed(&drawing, whole).ok()?;
        let mut pixels = image.as_bytes(0)?.to_vec();
        for [blue, _, red, _] in pixels.as_chunks_mut().0 {
            std::mem::swap(blue, red);
        }
        let picture = RgbaImage::from_raw(WIDTH as u32, HEIGHT as u32, pixels)?;
        let mut file = Cursor::new(Vec::new());
        picture.write_to(&mut file, ImageFormat::Png).ok()?;
        Some(file.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::off_screen::OffScreenApp;
    use crate::{
        plugins::tests::fonts::{boxes, read},
        theme::Theme,
    };

    fn renderer(app: &mut OffScreenApp) -> SvgRenderer {
        app.update(|cx| {
            theme::load_font(cx);
            cx.svg_renderer()
        })
    }

    fn card() -> Card {
        Card {
            colors: Theme::Night.colors(),
            typeface: None,
            title: words::SUMMARY.english.to_owned(),
            language: Language::English,
            day: jiff::civil::date(2026, 12, 28),
            songs: 12,
            seconds: 2880,
            singer: Some(("พี่เอ".to_owned(), 5)),
            song: Some(TopSong {
                title: "Moon".to_owned(),
                artist: Some("Somchai".to_owned()),
                times: 3,
            }),
            scores: Vec::new(),
        }
    }

    fn picture(card: &Card, svg: &SvgRenderer) -> RgbaImage {
        let png = card.draw(svg.clone()).png().unwrap();
        image::load_from_memory(&png).unwrap().into_rgba8()
    }

    #[test]
    fn a_card_has_at_most_three_lines_of_names() {
        let svg = renderer(&mut OffScreenApp::new());
        let expected = [
            "A night of songs",
            "28 December 2026",
            "12 songs",
            "48 min",
            "Top singer พี่เอ 5 songs",
            "Top song Moon 3 times",
            "Somchai",
        ];
        assert_eq!(card().texts(&svg), expected);
        // Without names, without a song that came twice, and from before the times were kept.
        let bare = Card {
            songs: 1,
            seconds: 0,
            singer: None,
            song: None,
            ..card()
        };
        assert_eq!(bare.texts(&svg), [expected[0], expected[1], "1 song"]);
    }

    #[test]
    fn a_name_is_cut_only_when_it_is_too_long_and_between_letters() {
        let svg = renderer(&mut OffScreenApp::new());
        let fit = |name| fit(name, NAME, NAME_WIDTH, Fonts(None), &svg);
        for name in ["", "Moon", "ที่นี่มีน้ำ"] {
            assert_eq!(fit(name), name);
        }
        let font = SvgTextFont {
            family: theme::FONT,
            size: NAME,
            weight: "400",
            style: "normal",
        };
        let long = "ที่นี่น้ำผู้ปิ่น".repeat(100);
        for name in [&long[..], &"W".repeat(60), &"i".repeat(10_000)] {
            let cut = fit(name);
            let start = cut.strip_suffix('…').unwrap();
            let letters: Vec<_> = name.graphemes(true).take(MOST_LETTERS + 1).collect();
            let count = start.graphemes(true).count();
            assert_eq!(start, letters[..count].concat());
            let width = |text: &str| svg.measure_text_width(text, &font).unwrap();
            assert!(width(&cut) <= NAME_WIDTH);
            // One more letter would not fit, unless there are more than anybody reads.
            let more = format!("{}…", letters[..=count].concat());
            assert!(width(&more) > NAME_WIDTH || count == MOST_LETTERS, "{cut}");
        }
    }

    #[test]
    fn the_scores_come_in_lines_with_whole_names() {
        let svg = renderer(&mut OffScreenApp::new());
        let with = |singers: u8| Card {
            scores: (0..singers)
                .map(|i| (format!("Singer {i}"), 100 - i))
                .collect(),
            ..card()
        };
        let texts = |singers| with(singers).texts(&svg)[7..].to_vec();
        assert!(texts(0).is_empty());
        assert_eq!(texts(2), ["Best scores Singer 0 100 Singer 1 99"]);
        let eight = texts(8);
        assert_eq!(eight.len(), 2, "{eight:?}");
        for singer in 0..8 {
            let entry = format!("Singer {singer} {}", 100 - singer);
            assert!(eight.concat().contains(&entry), "{entry} in {eight:?}");
        }
        // There is room for three lines, and the best ones are there.
        let most = texts(100);
        assert_eq!(most.len(), 3);
        assert_eq!(most[..1], eight[..1]);
        // The rest makes room for them.
        let sizes = |card: Card| -> Vec<f32> {
            let lines = card.lines(&svg).into_iter();
            lines.map(|(_, parts)| parts[0].size).collect()
        };
        assert_eq!(sizes(with(0))[0], TITLE);
        assert_eq!(sizes(with(1))[0], TITLE * BESIDE_SCORES);
        assert_eq!(sizes(with(1))[7], SMALL);
        let feet = |card: Card| -> Vec<f32> {
            let lines = card.lines(&svg).into_iter();
            lines.map(|(foot, _)| foot).collect()
        };
        let all = feet(with(0));
        let expected = all.iter().map(|foot| foot * BESIDE_SCORES);
        assert!(expected.chain([SCORE_FEET[0]]).eq(feet(with(1))));
        let gap = |card: Card| card.lines(&svg)[2].1[1].gap;
        assert_eq!((gap(with(0)), gap(with(1))), (GAP, GAP * BESIDE_SCORES));
        // A score is nearer to its name than to the next one.
        let gaps: Vec<_> = with(1).score_lines(&svg)[0]
            .iter()
            .map(|part| part.gap)
            .collect();
        assert_eq!(gaps, [0., 48., 16.]);
    }

    #[test]
    fn a_title_cannot_break_the_drawing() {
        let svg = renderer(&mut OffScreenApp::new());
        let mut card = card();
        let plain = picture(&card, &svg);
        for title in [
            "</text></svg>",
            "a & b",
            "\u{1}\n\u{ffff}",
            "\"'<!--",
            "]]>",
            "&#0;",
        ] {
            card.song.as_mut().unwrap().title = title.to_owned();
            card.singer.as_mut().unwrap().0 = title.to_owned();
            let picture = picture(&card, &svg);
            // The numbers above the names are the same, and the names are others.
            let above = |picture: &RgbaImage| picture.as_raw()[..WIDTH as usize * 4 * 760].to_vec();
            assert!(above(&picture) == above(&plain), "{title:?}");
            assert!(picture != plain, "{title:?}");
        }
    }

    /// Nothing reaches the edge, and the corner of the time of the new year is free.
    #[test]
    fn the_longest_card_has_room_in_every_language_and_theme() {
        let svg = renderer(&mut OffScreenApp::new());
        let long = "ที่นี่น้ำผู้ปิ่น".repeat(20);
        for (language, singers) in [
            (Language::Thai, 0),
            (Language::English, 0),
            (Language::Thai, 20),
        ] {
            for theme in Theme::ALL {
                let card = Card {
                    colors: theme.colors(),
                    typeface: None,
                    title: words::SUMMARY.of(language).to_string(),
                    language,
                    day: jiff::civil::date(2026, 11, 28),
                    songs: 888,
                    seconds: 23 * 3600 + 58 * 60,
                    singer: Some((long.clone(), 888)),
                    song: Some(TopSong {
                        title: long.clone(),
                        artist: Some(long.clone()),
                        times: 888,
                    }),
                    scores: vec![(long.clone(), 100); singers],
                };
                let picture = picture(&card, &svg);
                let background = picture.get_pixel(0, 0);
                assert_eq!(background.0[3], 255);
                let is_drawn = |x: u32, y: u32| picture.get_pixel(x, y) != background;
                let (width, height) = picture.dimensions();
                for (x, y, _) in picture.enumerate_pixels() {
                    let is_edge = x < 60 || x >= width - 60 || y < 40 || y >= height - 20;
                    let is_corner = x > width * 3 / 4 && y < height / 8;
                    assert!(!(is_edge || is_corner) || !is_drawn(x, y), "{x} {y}");
                }
            }
        }
    }

    #[test]
    fn only_what_stands_behind_something_has_a_gap() {
        let svg = renderer(&mut OffScreenApp::new());
        let source = card().draw(svg).source;
        let songs = source
            .split("<text ")
            .find(|line| line.contains(">12<"))
            .unwrap();
        let gaps: Vec<_> = songs
            .split("dx=\"")
            .skip(1)
            .map(|it| &it[..it.find('"').unwrap()])
            .collect();
        assert_eq!(gaps, ["0", "32"]);
    }

    /// In the typeface and the words of a look, with a title that would be wider than the picture.
    #[test]
    fn a_long_heading_gets_smaller_and_each_letter_has_its_font() {
        let mut app = OffScreenApp::new();
        let svg = renderer(&mut app);
        let typeface = Arc::new(read(&boxes(), "card"));
        app.update(|cx| {
            let file = typeface.file().to_vec();
            cx.text_system().add_fonts(vec![file.into()]).unwrap();
        });
        let fonts = Fonts(Some(&typeface));
        assert_eq!(
            fonts.runs("abที่c"),
            [
                ("Qaraoke-card", "ab"),
                (theme::FONT, "ที่"),
                ("Qaraoke-card", "c")
            ]
        );
        assert_eq!(fonts.runs(""), []);
        assert!(fonts.width("iii", 50., &svg) > Fonts(None).width("iii", 50., &svg));
        assert_eq!(
            fonts.width("ที่", 50., &svg),
            Fonts(None).width("ที่", 50., &svg)
        );

        let looked = Card {
            typeface: Some(typeface),
            title: "W".repeat(60),
            ..card()
        };
        assert_eq!(looked, looked.clone());
        let picture = picture(&looked, &svg);
        let background = *picture.get_pixel(0, 0);
        let wide = picture
            .enumerate_pixels()
            .filter(|(_, y, pixel)| *y < 170 && **pixel != background);
        let places: Vec<_> = wide.map(|(x, ..)| x).collect();
        let (left, right) = (places.iter().min().unwrap(), places.iter().max().unwrap());
        assert!((100..150).contains(left), "{left}");
        assert!((1770..1820).contains(right), "{right}");
    }
}
