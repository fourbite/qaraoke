//! Writes the section that says what a plugin is, while the plugin is compiled.

use crate::api::{API, MOST_ENDINGS, is_ending, is_ours};

/// What a plugin says about itself. [`reader!`](crate::reader) makes one.
pub struct About {
    pub name: &'static str,
    pub version: &'static str,
    pub by: &'static str,
    pub page: &'static str,
    pub opens: &'static [&'static str],
    pub with: &'static [&'static str],
}

impl About {
    /// How many bytes the section has. An ending that the app would refuse does not compile.
    pub const fn length(&self) -> usize {
        let mut at = 0;
        while at < self.opens.len() {
            assert!(
                !is_ours(self.opens[at]),
                "Qaraoke reads kar, mid, lyr and cur itself"
            );
            at += 1;
        }
        check(self.opens);
        check(self.with);
        self.write::<0>().length
    }

    /// The section, as JSON. `N` is its [`length`](Self::length).
    pub const fn section<const N: usize>(&self) -> [u8; N] {
        self.write().bytes
    }

    const fn write<const N: usize>(&self) -> Json<N> {
        // The number of the API has one digit.
        let json = Json::new().raw("{\"api\":").byte(b'0' + API as u8);
        let json = json.raw(",\"name\":").text(self.name);
        let json = json.raw(",\"version\":").text(self.version);
        let json = json.raw(",\"by\":").text(self.by);
        let json = json.raw(",\"page\":").text(self.page);
        let json = json.raw(",\"opens\":").list(self.opens);
        json.raw(",\"with\":").list(self.with).raw("}")
    }
}

const fn check(endings: &[&str]) {
    assert!(
        endings.len() <= MOST_ENDINGS,
        "a plugin has up to 8 endings in each list"
    );
    let mut at = 0;
    while at < endings.len() {
        assert!(
            is_ending(endings[at]),
            "an ending has 1 to 16 small letters and digits, and no dot"
        );
        at += 1;
    }
}

/// The start of a JSON text. What has no room is only counted.
struct Json<const N: usize> {
    bytes: [u8; N],
    length: usize,
}

impl<const N: usize> Json<N> {
    const fn new() -> Self {
        let (bytes, length) = ([0; N], 0);
        Self { bytes, length }
    }

    const fn byte(mut self, byte: u8) -> Self {
        if self.length < N {
            self.bytes[self.length] = byte;
        }
        self.length += 1;
        self
    }

    const fn raw(mut self, text: &str) -> Self {
        let mut at = 0;
        while at < text.len() {
            self = self.byte(text.as_bytes()[at]);
            at += 1;
        }
        self
    }

    const fn text(mut self, text: &str) -> Self {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        self = self.byte(b'"');
        let mut at = 0;
        while at < text.len() {
            self = match text.as_bytes()[at] {
                byte @ (b'"' | b'\\') => self.byte(b'\\').byte(byte),
                byte @ ..b' ' => {
                    let digits = [HEX[(byte >> 4) as usize], HEX[(byte & 15) as usize]];
                    self.raw("\\u00").byte(digits[0]).byte(digits[1])
                }
                byte => self.byte(byte),
            };
            at += 1;
        }
        self.byte(b'"')
    }

    const fn list(mut self, texts: &[&str]) -> Self {
        self = self.byte(b'[');
        let mut at = 0;
        while at < texts.len() {
            if at > 0 {
                self = self.byte(b',');
            }
            self = self.text(texts[at]);
            at += 1;
        }
        self.byte(b']')
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    const ABOUT: About = About {
        name: "คำร้อง \"LRC\"",
        version: "1.2",
        by: "a\\b\n\u{1f}",
        page: "",
        opens: &["lrc", "l2"],
        with: &[],
    };

    #[test]
    fn the_section_is_json_that_says_the_same() {
        const LENGTH: usize = ABOUT.length();
        const SECTION: [u8; LENGTH] = ABOUT.section();
        // The kit does this while a plugin is compiled, where nobody can see which lines are used.
        assert_eq!((ABOUT.length(), ABOUT.section()), (LENGTH, SECTION));
        let expected = json!({
            "api": 1,
            "name": "คำร้อง \"LRC\"",
            "version": "1.2",
            "by": "a\\b\n\u{1f}",
            "page": "",
            "opens": ["lrc", "l2"],
            "with": [],
        });
        assert_eq!(serde_json::from_slice::<Value>(&SECTION).unwrap(), expected);
    }

    /// While a plugin is compiled, this stops the compiler.
    #[test]
    fn an_ending_that_the_app_refuses_is_a_mistake() {
        let is_refused = |opens, with| {
            let about = About {
                opens,
                with,
                ..ABOUT
            };
            std::panic::catch_unwind(|| about.length()).is_err()
        };
        assert!(!is_refused(&["lrc", "abcdefghijklmn16"], &["mid", "kar"]));
        let nine = &["a", "b", "c", "d", "e", "f", "g", "h", "i"];
        assert!(!is_refused(&nine[..8], &nine[..8]));
        assert!(is_refused(nine, &[]) && is_refused(&["lrc"], nine));
        for wrong in [
            &["lrc", "LRC"],
            &["lrc", ".lrc"],
            &["lrc", ""],
            &["lrc", "abcdefghijklmno17"],
        ] {
            assert!(is_refused(wrong, &[]), "{wrong:?}");
            assert!(is_refused(&["lrc"], wrong), "{wrong:?}");
        }
        for ours in [
            &["lrc", "kar"],
            &["lrc", "mid"],
            &["lrc", "lyr"],
            &["lrc", "cur"],
        ] {
            assert!(is_refused(ours, &[]), "{ours:?}");
        }
    }
}
