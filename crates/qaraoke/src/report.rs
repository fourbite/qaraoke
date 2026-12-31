//! What a report has in it, and the links that take it out of the app. The app sends nothing itself: the mail
//! program or the browser of the person does, after they read it.

use crate::{
    language::Language,
    system::{self, VERSION},
    words::{self, APP_NAME},
};

/// Where a report by email goes. It is on the screen too, for a computer without a mail program.
pub const ADDRESS: &str = "qaraoke@fourbite.dev";

/// The page with the problems that are known.
pub const KNOWN_PROBLEMS: &str =
    "https://github.com/fourbite/qaraoke/blob/main/docs/known-problems.md";

/// The page that says where to ask. The places can change, and an app that is installed cannot.
pub const HELP: &str = "https://github.com/fourbite/qaraoke/blob/main/SUPPORT.md";

/// The form for a problem, whose fields are in `.github/ISSUE_TEMPLATE/problem.yml`.
const FORM: &str = "https://github.com/fourbite/qaraoke/issues/new?template=problem.yml";

/// Four things, and nothing else about the computer or the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// The version of the app that had the problem.
    pub version: String,
    /// The name of the system, with its version.
    pub system: String,
    /// The code of the problem, when it has one.
    pub code: Option<String>,
    /// How many plugins were on. Which ones is for the person to say.
    pub plugins: usize,
}

/// About the app as it is now, without a problem that is known.
impl Default for Report {
    fn default() -> Self {
        Self {
            version: VERSION.to_owned(),
            system: system::name(),
            code: None,
            plugins: 0,
        }
    }
}

impl Report {
    pub fn subject(&self) -> String {
        let about = format!("{APP_NAME} {}", self.version);
        match &self.code {
            Some(code) => format!("{about}, {code}"),
            None => about,
        }
    }

    /// All that is sent, below the subject.
    pub fn text(&self, language: Language) -> String {
        words::report(
            &self.version,
            &self.system,
            self.code.as_deref(),
            self.plugins,
        )
        .of(language)
        .clone()
    }

    /// A link that opens a new email with the report in it.
    pub fn email(&self, language: Language) -> String {
        let (subject, text) = (encode(&self.subject()), encode(&self.text(language)));
        format!("mailto:{ADDRESS}?subject={subject}&body={text}")
    }

    /// A link to the form on GitHub. It has no labels: GitHub refuses those from people who may not add them.
    pub fn form(&self) -> String {
        let (version, system) = (encode(&self.version), encode(&self.system));
        let link = format!("{FORM}&version={version}&system={system}");
        let link = match self.plugins {
            0 => link,
            plugins => format!("{link}&plugins={plugins}"),
        };
        match &self.code {
            Some(code) => format!("{link}&code={}", encode(code)),
            None => link,
        }
    }
}

/// A text as a part of a link. An email has both characters at the end of a line.
fn encode(text: &str) -> String {
    let mut encoded = String::new();
    for byte in text.bytes() {
        match byte {
            b'\n' => encoded.push_str("%0D%0A"),
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                encoded.push(char::from(byte));
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qr;

    const LANGUAGES: [Language; 2] = [Language::Thai, Language::English];

    fn report(code: Option<&str>) -> Report {
        Report {
            version: "0.2.0".to_owned(),
            system: "macos Version 27.2 (Build 26C5035a) aarch64".to_owned(),
            code: code.map(str::to_owned),
            plugins: 0,
        }
    }

    /// The names and values after the question mark, as the other side reads them.
    fn parts(link: &str) -> Vec<(&str, String)> {
        let (_, parts) = link.split_once('?').unwrap();
        let parts = parts.split('&').map(|part| part.split_once('=').unwrap());
        parts.map(|(name, value)| (name, decode(value))).collect()
    }

    fn decode(text: &str) -> String {
        let mut bytes = text.bytes();
        let mut decoded = Vec::new();
        while let Some(byte) = bytes.next() {
            assert!(byte.is_ascii_graphic(), "{text}");
            decoded.push(match byte {
                b'%' => {
                    let digits = [bytes.next().unwrap(), bytes.next().unwrap()];
                    u8::from_str_radix(std::str::from_utf8(&digits).unwrap(), 16).unwrap()
                }
                _ => byte,
            });
        }
        String::from_utf8(decoded).unwrap()
    }

    #[test]
    fn a_report_says_how_many_plugins_were_on() {
        assert!(!report(None).form().contains("plugins"));
        let report = Report {
            plugins: 2,
            ..report(None)
        };
        assert!(report.form().ends_with("&plugins=2"));
        assert!(report.text(Language::Thai).ends_with("ปลั๊กอิน 2"));
    }

    #[test]
    fn the_email_has_what_the_page_shows() {
        for language in LANGUAGES {
            for code in [None, Some("QK-7F3A")] {
                let report = report(code);
                let link = report.email(language);
                assert!(link.starts_with("mailto:qaraoke@fourbite.dev?"), "{link}");
                let text = report.text(language);
                let body = text.replace('\n', "\r\n");
                let expected = [("subject", report.subject()), ("body", body)];
                assert_eq!(parts(&link), expected);

                assert!(text.contains(&format!("Qaraoke 0.2.0\n{}", report.system)));
                assert_eq!(text.contains("QK-"), code.is_some());
                assert_eq!(report.subject().contains("QK-7F3A"), code.is_some());
            }
        }
    }

    #[test]
    fn the_form_gets_three_things_and_no_labels() {
        let report = report(Some("QK-7F3A"));
        let expected = [
            ("template", "problem.yml".to_owned()),
            ("version", "0.2.0".to_owned()),
            ("system", report.system.clone()),
            ("code", "QK-7F3A".to_owned()),
        ];
        assert_eq!(parts(&report.form()), expected);
        assert_eq!(parts(&self::report(None).form()), expected[..3]);
        // GitHub refuses one of about 8,000.
        assert!(report.form().len() < 300, "{}", report.form());
    }

    /// A field that has another name there stays empty, and nobody is told.
    #[test]
    fn the_form_has_these_fields() {
        let form = include_str!("../../../.github/ISSUE_TEMPLATE/problem.yml");
        for (name, _) in &parts(&report(Some("QK-7F3A")).form())[1..] {
            let id = format!("    id: {name}");
            assert!(form.lines().any(|line| line == id), "{name}");
        }
    }

    #[test]
    fn the_pages_are_there() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for page in [KNOWN_PROBLEMS, HELP] {
            let (_, file) = page.split_once("/blob/main/").unwrap();
            assert!(folder.join(file).is_file(), "{file}");
        }
    }

    /// More squares would be too small for a phone.
    #[test]
    fn the_qr_code_stays_small() {
        for language in LANGUAGES {
            let link = report(Some("QK-7F3A")).email(language);
            assert!(qr::code(&link).unwrap().size() <= 65, "{}", link.len());
        }
        assert!(qr::code(&"a".repeat(3000)).is_none());
    }
}
