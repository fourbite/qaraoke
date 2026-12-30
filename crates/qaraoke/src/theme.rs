//! Colour tokens and type from `docs/design.md`.

use std::borrow::Cow;

use gpui::{App, Global, Pixels, Rgba, Size, TextRun, Window, font, px, rgb, transparent_black};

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

/// How wide a text is on one line.
pub fn width(text: &str, text_size: Pixels, window: &Window) -> Pixels {
    let run = TextRun {
        len: text.len(),
        font: font(FONT),
        color: transparent_black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let system = window.text_system();
    let line = system.shape_line(text.to_owned().into(), text_size, &[run], None);
    line.width()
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

/// The one that the app has now is a global of GPUI, so that every view can ask for it.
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
    let texts = Theme::ALL.into_iter().flat_map(|theme| {
        let colors = theme.colors();
        [colors.text, colors.muted, colors.accent, colors.danger]
    });
    let darkest = texts.map(luminance_of).fold(1., f32::min);
    (darkest + 0.05) / CONTRAST - 0.05
}

pub fn background(cx: &App) -> Rgba {
    Theme::current(cx).colors().background
}

pub fn surface(cx: &App) -> Rgba {
    Theme::current(cx).colors().surface
}

pub fn text(cx: &App) -> Rgba {
    Theme::current(cx).colors().text
}

pub fn muted(cx: &App) -> Rgba {
    Theme::current(cx).colors().muted
}

pub fn accent(cx: &App) -> Rgba {
    Theme::current(cx).colors().accent
}

pub fn danger(cx: &App) -> Rgba {
    Theme::current(cx).colors().danger
}

pub fn fireworks(cx: &App) -> [Rgba; 4] {
    Theme::current(cx).colors().fireworks
}

#[cfg(test)]
pub fn contrast(one: Rgba, other: Rgba) -> f32 {
    let [one, other] = [one, other].map(|color| luminance_of(color) + 0.05);
    one.max(other) / one.min(other)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mixed(front: Rgba, part: f32, behind: Rgba) -> Rgba {
        let mix = |front: f32, behind: f32| front * part + behind * (1. - part);
        Rgba {
            r: mix(front.r, behind.r),
            g: mix(front.g, behind.g),
            b: mix(front.b, behind.b),
            a: 1.,
        }
    }

    #[test]
    fn the_contrast_is_the_one_of_wcag() {
        assert!((contrast(rgb(0xFFFFFF), rgb(0x000000)) - 21.).abs() < 0.01);
        assert!((contrast(rgb(0x767676), rgb(0xFFFFFF)) - 4.54).abs() < 0.01);
    }

    #[test]
    fn every_text_of_every_theme_can_be_read() {
        for theme in Theme::ALL {
            let it = theme.colors();
            let mut pairs = Vec::new();
            for text in [it.text, it.muted, it.accent, it.danger] {
                pairs.extend([(text, it.background), (text, it.surface)]);
            }
            // The selected row, and what is selected in the search.
            pairs.push((it.background, it.accent));
            pairs.push((it.text, mixed(it.accent, 0.35, it.surface)));
            for (text, behind) in pairs {
                let contrast = contrast(text, behind);
                assert!(
                    contrast >= CONTRAST,
                    "{theme:?}: {text:?} on {behind:?}: {contrast}"
                );
            }
        }
    }

    /// Somebody who does not see the hue still sees how far the line is sung.
    #[test]
    fn sung_and_not_sung_differ_in_brightness() {
        for theme in Theme::ALL {
            let it = theme.colors();
            let difference = contrast(it.text, it.accent);
            assert!(difference >= 1.5, "{theme:?}: {difference}");
            assert!(luminance_of(it.text) > luminance_of(it.accent));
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
