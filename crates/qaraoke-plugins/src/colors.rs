//! Which colours can be read on which. The rules are those of docs/design.md, for the themes of the app and for a look.

use crate::{Color, LookColors};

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

/// How much brighter text is at least than what is behind it.
pub(crate) const CONTRAST: f32 = 4.5;

/// The same for the lyrics that are not sung yet, next to those that are.
pub(crate) const SUNG_CONTRAST: f32 = 1.5;

/// How much of the accent is behind text that is selected in the search.
pub const SELECTED: f32 = 0.35;

/// Red, green and blue, each from 0 to 1.
type Channels = [f32; 3];

impl LookColors {
    /// Whether every text can be read wherever it stands, and is brighter than that, because the room is dark. Gives the
    /// first two colours that are too close, or stand the wrong way round.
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
                if !is_brighter(channels(color), channels(dark), CONTRAST) {
                    return Err([text, behind]);
                }
            }
        }
        let (text, accent) = (channels(self.text), channels(self.accent));
        // What is selected in the search.
        let selected = mixed(accent, SELECTED, channels(self.surface));
        // Somebody who does not see the hue still sees how far the line is sung.
        let is_sung_seen = is_brighter(text, accent, SUNG_CONTRAST);
        if is_sung_seen && is_brighter(text, selected, CONTRAST) {
            Ok(())
        } else {
            Err([Text, Accent])
        }
    }

    /// The luminance that a picture may have behind these texts.
    pub fn brightest_behind(&self) -> f32 {
        let texts = [self.text, self.muted, self.accent, self.danger];
        let texts = texts.map(|text| luminance(channels(text).map(linear)));
        (texts.into_iter().fold(1., f32::min) + 0.05) / CONTRAST - 0.05
    }
}

/// How much of a picture the darkness on it takes, from 0 to 1. The picture may be as bright as `is` says, and the texts on
/// it bear no more than `limit`.
pub fn veil(limit: f32, is: f32) -> f32 {
    // A channel with half its value gives less than half its light, so this is never too little.
    1. - (limit / is).clamp(0., 1.)
}

fn channels(color: Color) -> Channels {
    color.map(|channel| f32::from(channel) / 255.)
}

fn mixed(front: Channels, part: f32, behind: Channels) -> Channels {
    std::array::from_fn(|channel| front[channel] * part + behind[channel] * (1. - part))
}

fn is_brighter(one: Channels, other: Channels, by: f32) -> bool {
    // untested: no two colours with whole numbers have exactly the contrast that is wanted
    contrast(one, other) >= by
}

/// The contrast as in WCAG 2, from 1 to 21, or less than 1 when the first one is the darker one.
pub fn contrast(one: Channels, other: Channels) -> f32 {
    let [one, other] = [one, other].map(|color| luminance(color.map(linear)) + 0.05);
    one / other
}

/// From a channel of a colour, 0 to 1, to the light it gives.
pub fn linear(channel: f32) -> f32 {
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

/// The gray that gives this much light, as a channel from 0 to 1.
pub fn gray_of(light: f32) -> f32 {
    if light <= 0.04045 / 12.92 {
        light * 12.92
    } else {
        1.055 * light.powf(1. / 2.4) - 0.055
    }
}

/// How bright red, green and blue light look together, as in WCAG 2.
pub fn luminance([red, green, blue]: Channels) -> f32 {
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

#[cfg(test)]
mod tests {
    use super::{Token::*, *};

    const NIGHT: LookColors = LookColors {
        background: [0x0B, 0x0B, 0x12],
        surface: [0x17, 0x17, 0x22],
        text: [0xF5, 0xF3, 0xFF],
        muted: [0xA3, 0xA0, 0xB8],
        accent: [0xFF, 0xB2, 0x24],
        danger: [0xFF, 0x63, 0x69],
        fireworks: [[0; 3]; 4],
    };

    #[test]
    fn the_contrast_is_the_one_of_wcag() {
        let of = |one, other| contrast(channels(one), channels(other));
        assert!((of([255; 3], [0; 3]) - 21.).abs() < 0.01);
        assert!((of([255; 3], [0x76; 3]) - 4.54).abs() < 0.01);
        assert!((of([0; 3], [255; 3]) - 1. / 21.).abs() < 0.001);
        assert!((of([255, 0, 0], [0; 3]) - 5.25).abs() < 0.01);
        assert!((of([0, 0, 255], [0; 3]) - 2.44).abs() < 0.01);
        assert!((of([10; 3], [0; 3]) - 1.0607).abs() < 0.001);
    }

    #[test]
    fn a_picture_that_is_too_bright_is_darkened_to_the_limit() {
        for (limit, expected) in [(0.25, 0.5), (0.5, 0.), (0.7, 0.), (0., 1.), (-1., 1.)] {
            assert_eq!(veil(limit, 0.5), expected, "{limit}");
        }
    }

    #[test]
    fn a_mix_is_between_both() {
        let mixed = mixed([1., 0., 0.5], 0.25, [0., 1., 0.5]);
        assert_eq!(mixed, [0.25, 0.75, 0.5]);
    }

    #[test]
    fn two_colors_that_are_too_close_are_named() {
        assert_eq!(NIGHT.check(), Ok(()));
        let refused = |change: fn(&mut LookColors)| {
            let mut colors = NIGHT;
            change(&mut colors);
            colors.check().unwrap_err()
        };
        assert_eq!(refused(|it| it.text = [0x70; 3]), [Text, Background]);
        assert_eq!(refused(|it| it.muted = [0x75; 3]), [Muted, Background]);
        assert_eq!(refused(|it| it.muted = [0x7A; 3]), [Muted, Surface]);
        assert_eq!(refused(|it| it.accent = it.surface), [Accent, Background]);
        assert_eq!(
            refused(|it| it.danger = [0x5C, 0x20, 0x20]),
            [Danger, Background]
        );
        assert_eq!(refused(|it| it.surface = [0x7A; 3]), [Text, Surface]);
        // Both can be read, but not told apart, or the sung one is the brighter one.
        assert_eq!(refused(|it| it.accent = [0xE0; 3]), [Text, Accent]);
        let swapped = refused(|it| std::mem::swap(&mut it.text, &mut it.accent));
        assert_eq!(swapped, [Text, Accent]);
        // Told apart, but not when the accent is behind it.
        let close = LookColors {
            surface: [0x3A; 3],
            text: [0xDD; 3],
            muted: [0xBB; 3],
            accent: [0xB4; 3],
            danger: [0xBB; 3],
            ..NIGHT
        };
        assert!(contrast(channels(close.text), channels(close.accent)) >= SUNG_CONTRAST);
        assert_eq!(close.check(), Err([Text, Accent]));
    }

    /// Dark letters on white have the same contrast, and light up the room.
    #[test]
    fn a_light_look_is_refused() {
        let light = LookColors {
            background: [0xFF; 3],
            surface: [0xF0; 3],
            text: [0x40; 3],
            muted: [0x30; 3],
            accent: [0; 3],
            danger: [0x30, 0, 0],
            ..NIGHT
        };
        assert_eq!(light.check(), Err([Text, Background]));
    }

    #[test]
    fn the_darkest_text_says_how_bright_a_picture_can_be() {
        // The danger of this one is the darkest.
        let darkest = luminance(channels(NIGHT.danger).map(linear));
        let expected = (darkest + 0.05) / 4.5 - 0.05;
        assert!((NIGHT.brightest_behind() - expected).abs() < 1e-6);
        assert!((0.02..0.05).contains(&expected), "{expected}");
    }

    #[test]
    fn a_gray_gives_the_light_that_it_was_made_for() {
        for light in [0., 0.001, 0.0031, 0.0032, 0.035, 0.5, 1.] {
            let gray = gray_of(light);
            assert!((linear(gray) - light).abs() < 1e-4, "{light}: {gray}");
        }
        assert!((gray_of(1.) - 1.).abs() < 1e-6);
        assert!((gray_of(0.2140) - 0.5).abs() < 1e-3);
    }
}
