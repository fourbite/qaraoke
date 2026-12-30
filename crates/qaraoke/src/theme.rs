//! Colour tokens and type from `docs/design.md`.

use std::{borrow::Cow, sync::Arc};

use gpui::{
    App, Font, FontFallbacks, Global, Pixels, Rgba, Size, TextRun, Window, font, px, rgb,
    transparent_black,
};

use qaraoke_plugins::Typeface;

/// The family name inside the bundled font file.
pub const FONT: &str = "Noto Sans Thai";

/// The bundled font file.
pub const FONT_FILE: &[u8] = include_bytes!("../assets/fonts/NotoSansThai-Regular.ttf");

/// Line height for one unit of text size. Thai stacks marks above and below.
pub const LINE_HEIGHT: f32 = 1.5;

/// Makes [`FONT`] available, so that every computer shows the same letters.
pub fn load_font(cx: &App) {
    cx.text_system()
        .add_fonts(vec![Cow::Borrowed(FONT_FILE)])
        .expect("the bundled font is a font");
}

/// The size of the text around the lyrics, for a window. It is read from as far away as they are.
pub fn text_size(window: Size<Pixels>) -> Pixels {
    (window.height * 0.032).max(px(18.))
}

/// A value for each token.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    pub background: Rgba,
    pub surface: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub accent: Rgba,
    pub danger: Rgba,
    /// One for each burst in turn. None is close to `text`, which the greeting is written in.
    pub fireworks: [Rgba; 4],
}

/// Two of these can be too close to each other to be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token {
    Background,
    Surface,
    Text,
    Muted,
    Accent,
    Danger,
}

impl Colors {
    /// The rules for our own themes and for those of others: every text can be read wherever it stands, and is brighter
    /// than that, because the room is dark. Gives the first two colours that are too close, or stand the wrong way round.
    pub fn check(&self) -> Result<(), [Token; 2]> {
        use Token::*;
        let texts = [
            (Text, self.text),
            (Muted, self.muted),
            (Accent, self.accent),
            (Danger, self.danger),
        ];
        for (text, color) in texts {
            for (behind, dark) in [(Background, self.background), (Surface, self.surface)] {
                // The selected row has it the other way round, with the same contrast.
                // untested: no two colours with whole numbers have exactly this contrast
                if brighter(color, dark) < CONTRAST {
                    return Err([text, behind]);
                }
            }
        }
        // What is selected in the search.
        let selected = mixed(self.accent, SELECTED, self.surface);
        // Somebody who does not see the hue still sees how far the line is sung.
        // untested: the same, for exactly this contrast
        let is_sung_seen = brighter(self.text, self.accent) >= SUNG_CONTRAST;
        // untested: the same, for exactly this contrast
        if brighter(self.text, selected) < CONTRAST || !is_sung_seen {
            return Err([Text, Accent]);
        }
        Ok(())
    }

    /// The luminance that a picture may have behind these texts.
    fn brightest_behind(&self) -> f32 {
        let texts = [self.text, self.muted, self.accent, self.danger];
        let darkest = texts.map(luminance_of).into_iter().fold(1., f32::min);
        (darkest + 0.05) / CONTRAST - 0.05
    }
}

impl From<qaraoke_plugins::LookColors> for Colors {
    fn from(look: qaraoke_plugins::LookColors) -> Self {
        let color = |[red, green, blue]: qaraoke_plugins::Color| {
            rgb(u32::from_be_bytes([0, red, green, blue]))
        };
        Self {
            background: color(look.background),
            surface: color(look.surface),
            text: color(look.text),
            muted: color(look.muted),
            accent: color(look.accent),
            danger: color(look.danger),
            fireworks: look.fireworks.map(color),
        }
    }
}

/// What a look has on top of the theme. The theme below stays the one that somebody chose, and shows again when this is
/// gone.
#[derive(Clone, Default)]
pub struct OnTop {
    pub colors: Option<Colors>,
    pub typeface: Option<Arc<Typeface>>,
}

impl Global for OnTop {}

/// The colours that everything has now.
pub fn colors(cx: &App) -> Colors {
    let on_top = cx.try_global::<OnTop>().and_then(|it| it.colors);
    on_top.unwrap_or_else(|| Theme::current(cx).colors())
}

/// The typeface of the look that is on.
pub fn typeface(cx: &App) -> Option<Arc<Typeface>> {
    cx.try_global::<OnTop>()?.typeface.clone()
}

/// The font for every text. Ours has the letters that the one of a look does not have.
pub fn text_font(cx: &App) -> Font {
    typeface(cx).map_or_else(|| font(FONT), |typeface| font_of(&typeface))
}

/// The size at which a sentence of a look is as wide as `room` at most, from the usual one down to the smallest that can be
/// read. It takes more lines when that is still too wide.
pub fn fitting(
    text: &str,
    usual: Pixels,
    smallest: Pixels,
    room: Pixels,
    window: &Window,
    cx: &App,
) -> Pixels {
    let run = TextRun {
        len: text.len(),
        font: text_font(cx),
        color: transparent_black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let system = window.text_system();
    let line = system.shape_line(text.to_owned().into(), usual, &[run], None);
    if line.width() <= room {
        usual
    } else {
        // Whole pixels, so that rounding does not make it a little too wide.
        (usual * (room / line.width())).floor().max(smallest)
    }
}

pub fn font_of(typeface: &Typeface) -> Font {
    Font {
        fallbacks: Some(FontFallbacks::from_fonts(vec![FONT.to_owned()])),
        ..font(typeface.family().to_owned())
    }
}

/// The one of ours that somebody chose, which a look can be on top of. It is a global of GPUI, so that every view can ask for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Night,
    Sea,
    Forest,
    Rose,
}

impl Global for Theme {}

impl Theme {
    pub const ALL: [Self; 4] = [Self::Night, Self::Sea, Self::Forest, Self::Rose];

    pub fn current(cx: &App) -> Self {
        cx.try_global().copied().unwrap_or_default()
    }

    /// Shows everything in this theme from now on.
    pub fn show(self, cx: &mut App) {
        cx.set_global(self);
        cx.refresh_windows();
    }

    /// For the settings.
    pub fn code(self) -> &'static str {
        match self {
            Self::Night => "night",
            Self::Sea => "sea",
            Self::Forest => "forest",
            Self::Rose => "rose",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|theme| theme.code() == code)
    }

    /// The one some places further. After the last one comes the first again.
    pub fn step(self, by: i8) -> Self {
        let place = self as isize + isize::from(by);
        Self::ALL[place.rem_euclid(Self::ALL.len() as isize) as usize]
    }

    /// Each is checked by a test against the design and for its contrast.
    pub fn colors(self) -> Colors {
        let [
            background,
            surface,
            text,
            muted,
            accent,
            danger,
            third,
            fourth,
        ] = match self {
            Self::Night => [
                0x0B0B12, 0x171722, 0xF5F3FF, 0xA3A0B8, 0xFFB224, 0xFF6369, 0x5CC8FF, 0xB58CFF,
            ],
            Self::Sea => [
                0x061420, 0x0E2333, 0xEEF8FF, 0x93ADBF, 0x2FD0C8, 0xFF7A73, 0xFFC857, 0x7AA2FF,
            ],
            Self::Forest => [
                0x0A140D, 0x15241A, 0xF3FBEF, 0x9DB3A0, 0xA4D63A, 0xFF7B6B, 0xFFC24B, 0x5FD6C0,
            ],
            Self::Rose => [
                0x180A12, 0x28141F, 0xFFF2F6, 0xBFA0AE, 0xFF8FB4, 0xFFA24A, 0xC79BFF, 0x6FCBFF,
            ],
        }
        .map(rgb);
        Colors {
            background,
            surface,
            text,
            muted,
            accent,
            danger,
            fireworks: [accent, danger, third, fourth],
        }
    }
}

/// How much brighter text is at least than what is behind it, or the other way round.
const CONTRAST: f32 = 4.5;

/// The same for the lyrics that are not sung yet, next to those that are.
const SUNG_CONTRAST: f32 = 1.5;

/// How much of the accent is behind text that is selected in the search.
pub const SELECTED: f32 = 0.35;

fn mixed(front: Rgba, part: f32, behind: Rgba) -> Rgba {
    let mix = |front: f32, behind: f32| front * part + behind * (1. - part);
    Rgba {
        r: mix(front.r, behind.r),
        g: mix(front.g, behind.g),
        b: mix(front.b, behind.b),
        a: 1.,
    }
}

/// The contrast as in WCAG 2, from 1 to 21, or less than 1 when the first one is the darker one.
fn brighter(one: Rgba, other: Rgba) -> f32 {
    (luminance_of(one) + 0.05) / (luminance_of(other) + 0.05)
}

/// From a channel of a colour, 0 to 1, to the light it gives.
pub fn linear(channel: f32) -> f32 {
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

/// The way back.
pub fn from_linear(light: f32) -> f32 {
    if light <= 0.0031308 {
        light * 12.92
    } else {
        1.055 * light.powf(1. / 2.4) - 0.055
    }
}

/// How bright red, green and blue light look together, as in WCAG 2.
pub fn luminance([red, green, blue]: [f32; 3]) -> f32 {
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

fn luminance_of(color: Rgba) -> f32 {
    luminance([color.r, color.g, color.b].map(linear))
}

/// The luminance that a picture may have behind the text of any theme. It is the same for all of them, so that
/// a picture that was made dark enough stays so with another one.
pub fn brightest_behind_text() -> f32 {
    let limits = Theme::ALL.map(|theme| theme.colors().brightest_behind());
    limits.into_iter().fold(1., f32::min)
}

/// How much of a picture the darkness on it takes, from 0 to 1. A picture is dark enough for our own themes when it is
/// read, and the texts of a look can be darker than those.
pub fn veil(cx: &App) -> f32 {
    // A channel with half its value gives less than half its light, so this is never too little.
    1. - (colors(cx).brightest_behind() / brightest_behind_text()).clamp(0., 1.)
}

pub fn background(cx: &App) -> Rgba {
    colors(cx).background
}

pub fn surface(cx: &App) -> Rgba {
    colors(cx).surface
}

pub fn text(cx: &App) -> Rgba {
    colors(cx).text
}

pub fn muted(cx: &App) -> Rgba {
    colors(cx).muted
}

pub fn accent(cx: &App) -> Rgba {
    colors(cx).accent
}

pub fn danger(cx: &App) -> Rgba {
    colors(cx).danger
}

pub fn fireworks(cx: &App) -> [Rgba; 4] {
    colors(cx).fireworks
}

#[cfg(test)]
pub fn contrast(one: Rgba, other: Rgba) -> f32 {
    brighter(one, other).max(brighter(other, one))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_contrast_is_the_one_of_wcag() {
        assert!((contrast(rgb(0xFFFFFF), rgb(0x000000)) - 21.).abs() < 0.01);
        assert!((contrast(rgb(0x767676), rgb(0xFFFFFF)) - 4.54).abs() < 0.01);
    }

    #[test]
    fn every_text_of_every_theme_can_be_read() {
        for theme in Theme::ALL {
            assert_eq!(theme.colors().check(), Ok(()), "{theme:?}");
        }
    }

    #[test]
    fn two_colors_that_are_too_close_are_named() {
        use Token::*;
        let night = Theme::Night.colors();
        let refused = |change: fn(&mut Colors)| {
            let mut colors = night;
            change(&mut colors);
            colors.check().unwrap_err()
        };
        assert_eq!(refused(|it| it.text = rgb(0x707070)), [Text, Background]);
        assert_eq!(refused(|it| it.muted = rgb(0x757575)), [Muted, Background]);
        assert_eq!(refused(|it| it.muted = rgb(0x7A7A7A)), [Muted, Surface]);
        assert_eq!(refused(|it| it.accent = it.surface), [Accent, Background]);
        assert_eq!(
            refused(|it| it.danger = rgb(0x5C2020)),
            [Danger, Background]
        );
        assert_eq!(refused(|it| it.surface = rgb(0x7A7A7A)), [Text, Surface]);
        // Both can be read, but not told apart, or the sung one is the brighter one.
        assert_eq!(refused(|it| it.accent = rgb(0xE0E0E0)), [Text, Accent]);
        assert_eq!(
            refused(|it| std::mem::swap(&mut it.text, &mut it.accent)),
            [Text, Accent]
        );
        // Told apart, but not when the accent is behind it.
        let close = Colors {
            surface: rgb(0x3A3A3A),
            text: rgb(0xDDDDDD),
            muted: rgb(0xBBBBBB),
            accent: rgb(0xB4B4B4),
            danger: rgb(0xBBBBBB),
            ..night
        };
        assert!(brighter(close.text, close.accent) >= SUNG_CONTRAST);
        assert_eq!(close.check(), Err([Text, Accent]));
    }

    /// Dark letters on white have the same contrast, and light up the room.
    #[test]
    fn a_light_theme_is_refused() {
        let light = Colors {
            background: rgb(0xFFFFFF),
            surface: rgb(0xF0F0F0),
            text: rgb(0x404040),
            muted: rgb(0x303030),
            accent: rgb(0x000000),
            danger: rgb(0x300000),
            ..Theme::Night.colors()
        };
        assert_eq!(light.check(), Err([Token::Text, Token::Background]));
    }

    #[test]
    fn the_design_page_has_these_colors() {
        let page = include_str!("../../../docs/design.md");
        let (_, table) = page
            .split_once("| Token | Night | Sea | Forest | Rose | Use |")
            .unwrap();
        // Git may end the lines in another way on Windows.
        let rows = table.lines().skip(2).take_while(|row| row.starts_with('|'));
        let hex = |color: Rgba| format!("{:06X}", u32::from(color) >> 8);
        let cells = |row: &str| -> Vec<String> {
            let cells = row.split('|').skip(2).take(Theme::ALL.len());
            cells
                .map(|cell| cell.replace(['`', '#', ' '], ""))
                .collect()
        };
        let in_table: Vec<_> = rows.map(cells).collect();
        let row = |colors: fn(Colors) -> Vec<Rgba>| {
            let cell = |theme: Theme| {
                colors(theme.colors())
                    .into_iter()
                    .map(hex)
                    .collect::<Vec<_>>()
            };
            Theme::ALL.map(|theme| cell(theme).join(",")).to_vec()
        };
        let expected = [
            row(|it| vec![it.background]),
            row(|it| vec![it.surface]),
            row(|it| vec![it.text]),
            row(|it| vec![it.muted]),
            row(|it| vec![it.accent]),
            row(|it| vec![it.danger]),
            row(|it| it.fireworks.to_vec()),
        ];
        assert_eq!(in_table, expected);
    }

    #[test]
    fn a_step_goes_through_all_themes_and_round() {
        let mut theme = Theme::Night;
        for next in [Theme::Sea, Theme::Forest, Theme::Rose, Theme::Night] {
            assert_eq!(next.step(-1), theme);
            theme = theme.step(1);
            assert_eq!(theme, next);
        }
    }

    #[test]
    fn a_theme_that_was_kept_is_found_again() {
        for theme in Theme::ALL {
            assert_eq!(Theme::from_code(theme.code()), Some(theme));
        }
        assert_eq!(Theme::from_code("day"), None);
    }
}
