//! Colour tokens and type from `docs/design.md`.

use std::{borrow::Cow, sync::Arc};

use gpui::{
    App, Font, FontFallbacks, Global, Pixels, Rgba, Size, TextRun, Window, font, px, rgb,
    transparent_black,
};

use qaraoke_plugins::{Color, LookColors, Typeface};
pub use qaraoke_plugins::{SELECTED, linear, luminance};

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

impl From<LookColors> for Colors {
    fn from(look: LookColors) -> Self {
        let color = |[red, green, blue]: Color| rgb(u32::from_be_bytes([0, red, green, blue]));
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
    pub colors: Option<LookColors>,
    pub typeface: Option<Arc<Typeface>>,
}

impl Global for OnTop {}

/// The colours that everything has now.
pub fn colors(cx: &App) -> Colors {
    look_colors(cx).into()
}

fn look_colors(cx: &App) -> LookColors {
    let on_top = cx.try_global::<OnTop>().and_then(|it| it.colors);
    on_top.unwrap_or_else(|| Theme::current(cx).tokens())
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
    let wide = width(text, usual, window, cx);
    if wide <= room {
        usual
    } else {
        // Whole pixels, so that rounding does not make it a little too wide.
        (usual * (room / wide)).floor().max(smallest)
    }
}

/// How wide a text is on one line, in the font for every text.
pub fn width(text: &str, text_size: Pixels, window: &Window, cx: &App) -> Pixels {
    let run = TextRun {
        len: text.len(),
        font: text_font(cx),
        color: transparent_black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let system = window.text_system();
    let line = system.shape_line(text.to_owned().into(), text_size, &[run], None);
    line.width()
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

    pub fn colors(self) -> Colors {
        self.tokens().into()
    }

    /// Each is checked by a test against the design and for its contrast.
    fn tokens(self) -> LookColors {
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
        .map(|color: u32| {
            let [_, color @ ..] = color.to_be_bytes();
            color
        });
        LookColors {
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

/// The way back.
pub fn from_linear(light: f32) -> f32 {
    if light <= 0.0031308 {
        light * 12.92
    } else {
        1.055 * light.powf(1. / 2.4) - 0.055
    }
}

/// The luminance that a picture may have behind the text of any theme. It is the same for all of them, so that
/// a picture that was made dark enough stays so with another one.
pub fn brightest_behind_text() -> f32 {
    let limits = Theme::ALL.map(|theme| theme.tokens().brightest_behind());
    limits.into_iter().fold(1., f32::min)
}

/// The same for the texts that everything has now.
pub fn brightest_behind(cx: &App) -> f32 {
    look_colors(cx).brightest_behind()
}

/// How much of a picture the darkness on it takes, from 0 to 1. A picture is dark enough for our own themes when it is
/// read, and the texts of a look can be darker than those.
pub fn veil(cx: &App) -> f32 {
    let look = cx.try_global::<OnTop>().and_then(|it| it.colors);
    look.map_or(0., |colors| {
        qaraoke_plugins::veil(colors.brightest_behind(), brightest_behind_text())
    })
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
    let [one, other] = [one, other].map(|color| [color.r, color.g, color.b]);
    let contrast = qaraoke_plugins::contrast(one, other);
    contrast.max(1. / contrast)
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
            assert_eq!(theme.tokens().check(), Ok(()), "{theme:?}");
        }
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
