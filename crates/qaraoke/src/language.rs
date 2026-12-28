//! The language of the interface. `words.rs` has the texts.

use gpui::{App, Global};

/// The one that the app has now is a global of GPUI, so that every view can ask for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    Thai,
    /// For everybody whose own language is not here.
    #[default]
    English,
}

impl Global for Language {}

impl Language {
    pub const ALL: [Self; 2] = [Self::Thai, Self::English];

    pub fn current(cx: &App) -> Self {
        cx.try_global().copied().unwrap_or_default()
    }

    /// Shows everything in this language from now on.
    pub fn show(self, cx: &mut App) {
        cx.set_global(self);
        cx.refresh_windows();
    }

    /// For a tag as the system has it, such as `th-TH`.
    pub fn from_tag(tag: &str) -> Self {
        let language = tag.split(['-', '_']).next().unwrap_or_default();
        Self::from_code(&language.to_ascii_lowercase()).unwrap_or_default()
    }

    /// For the number that Windows has for a language and its country, such as 0x041E.
    pub fn from_windows(id: u16) -> Self {
        const THAI: u16 = 0x1E;
        // The country is in the bits above these ten.
        if id % 0x400 == THAI {
            Self::Thai
        } else {
            Self::English
        }
    }

    /// For the settings.
    pub fn code(self) -> &'static str {
        match self {
            Self::Thai => "th",
            Self::English => "en",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|language| language.code() == code)
    }

    /// The one on this side of the two: the left one for a negative step.
    pub fn toward(step: i8) -> Self {
        if step.is_negative() {
            Self::Thai
        } else {
            Self::English
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_thai_system_gets_thai() {
        for tag in ["th", "th-TH", "th_TH", "TH-th", "th-Thai-TH"] {
            assert_eq!(Language::from_tag(tag), Language::Thai, "{tag}");
        }
        // English in Thailand, Tamil with another first letter only, and nothing at all.
        for tag in ["en-TH", "en", "ta-IN", "tha-x", "lo-LA", ""] {
            assert_eq!(Language::from_tag(tag), Language::English, "{tag}");
        }
    }

    #[test]
    fn only_a_windows_in_thai_gets_thai() {
        assert_eq!(Language::from_windows(0x041E), Language::Thai);
        // English in the United States and in Singapore, Lao, and nothing at all.
        for id in [0x0409, 0x4809, 0x0454, 0] {
            assert_eq!(Language::from_windows(id), Language::English, "{id:#x}");
        }
    }

    #[test]
    fn a_choice_that_was_kept_is_found_again() {
        for language in Language::ALL {
            assert_eq!(Language::from_code(language.code()), Some(language));
        }
        assert_eq!(Language::from_code("de"), None);
    }
}
