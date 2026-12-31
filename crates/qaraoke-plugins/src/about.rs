//! What a plugin says about itself.

use serde_json::Value;

use crate::{
    Refusal,
    api::{API, MOST_ENDINGS, is_ending, is_ours},
    package::line,
};

const MAX_BYTES: usize = 4 * 1024;

/// The texts are plain and on one line, as those of a package are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct About {
    pub name: String,
    pub version: String,
    pub by: String,
    /// Where to read more, or nothing.
    pub page: String,
    /// The endings of the files it reads, in small letters and without a dot.
    pub opens: Vec<String>,
    /// The endings of the files with the same name that it needs too.
    pub with: Vec<String>,
}

impl About {
    pub(crate) fn read(section: &[u8]) -> Result<Self, Refusal> {
        if section.len() > MAX_BYTES {
            return Err(Refusal::BadSection);
        }
        let section: Value = serde_json::from_slice(section).map_err(|_| Refusal::BadSection)?;
        // This comes first, because the rest can be different in another one.
        match section["api"].as_u64() {
            Some(API) => {}
            Some(other) => return Err(Refusal::OtherApi(other)),
            None => return Err(Refusal::BadSection),
        }
        let about = Self::from_fields(&section).ok_or(Refusal::BadSection)?;
        match about.opens.iter().find(|ending| is_ours(ending)) {
            Some(ending) => Err(Refusal::OpensOurs(ending.clone())),
            None => Ok(about),
        }
    }

    fn from_fields(section: &Value) -> Option<Self> {
        let text = |field, most| line(section[field].as_str()?, most);
        let about = Self {
            name: text("name", 40)?,
            version: text("version", 20)?,
            by: text("by", 40)?,
            page: page(&section["page"])?,
            opens: endings(&section["opens"])?,
            with: endings(&section["with"])?,
        };
        (!about.opens.is_empty()).then_some(about)
    }
}

/// It can be left empty.
fn page(value: &Value) -> Option<String> {
    let page = value.as_str()?;
    if page.is_empty() {
        Some(String::new())
    } else {
        line(page, 200)
    }
}

fn endings(list: &Value) -> Option<Vec<String>> {
    let list = list.as_array().filter(|list| list.len() <= MOST_ENDINGS)?;
    let list = list.iter();
    list.map(|ending| ending.as_str().filter(|e| is_ending(e)).map(str::to_owned))
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn good() -> Value {
        json!({
            "api": 1,
            "name": "คำร้อง LRC",
            "version": "1.2",
            "by": "Somebody",
            "page": "https://example.com",
            "opens": ["lrc", "l2"],
            "with": ["mid"],
        })
    }

    fn read(section: &Value) -> Result<About, Refusal> {
        About::read(section.to_string().as_bytes())
    }

    fn with(field: &str, value: Value) -> Result<About, Refusal> {
        let mut section = good();
        section[field] = value;
        read(&section)
    }

    #[test]
    fn a_section_is_read() {
        let about = About {
            name: "คำร้อง LRC".into(),
            version: "1.2".into(),
            by: "Somebody".into(),
            page: "https://example.com".into(),
            opens: vec!["lrc".into(), "l2".into()],
            with: vec!["mid".into()],
        };
        assert_eq!(read(&good()), Ok(about.clone()));
        // A field that a later version of the kit may add.
        assert_eq!(with("more", json!([1])), Ok(about));
        assert_eq!(with("with", json!([])).unwrap().with, [""; 0]);
    }

    #[test]
    fn every_field_is_needed_and_has_its_kind() {
        for field in ["api", "name", "version", "by", "page", "opens", "with"] {
            let mut section = good();
            section.as_object_mut().unwrap().remove(field);
            assert_eq!(read(&section), Err(Refusal::BadSection), "no {field}");
            let wrong = with(field, json!({}));
            assert_eq!(wrong, Err(Refusal::BadSection), "{field}");
        }
        assert_eq!(with("name", json!("")), Err(Refusal::BadSection));
        assert_eq!(with("opens", json!([])), Err(Refusal::BadSection));
        assert_eq!(About::read(b"not JSON"), Err(Refusal::BadSection));
    }

    #[test]
    fn an_ending_is_short_and_has_only_small_letters_and_digits() {
        let longest = "a".repeat(16);
        assert_eq!(with("opens", json!([longest])).unwrap().opens, [longest]);
        for ending in ["", ".lrc", "LRC", "l/c", "ลร", &"a".repeat(17)] {
            for field in ["opens", "with"] {
                let result = with(field, json!([ending]));
                assert_eq!(result, Err(Refusal::BadSection), "{ending:?}");
            }
        }
    }

    #[test]
    fn a_plugin_has_up_to_eight_endings() {
        let endings: Vec<_> = (0..9).map(|number| format!("e{number}")).collect();
        for field in ["opens", "with"] {
            assert!(with(field, json!(endings[..8])).is_ok(), "{field}");
            let result = with(field, json!(endings));
            assert_eq!(result, Err(Refusal::BadSection), "{field}");
        }
    }

    #[test]
    fn another_api_is_told_apart_from_a_broken_section() {
        let section = json!({"api": 2, "name": {"th": "ชื่อ"}});
        assert_eq!(read(&section), Err(Refusal::OtherApi(2)));
        assert_eq!(with("api", json!(0)), Err(Refusal::OtherApi(0)));
        assert_eq!(with("api", json!("1")), Err(Refusal::BadSection));
    }

    #[test]
    fn our_own_files_are_not_opened() {
        for ending in ["kar", "mid", "lyr", "cur"] {
            let result = with("opens", json!(["lrc", ending]));
            assert_eq!(result, Err(Refusal::OpensOurs(ending.into())));
        }
    }

    #[test]
    fn a_section_has_up_to_4_kb() {
        let length = good().to_string().len();
        // Nobody reads this field.
        let fitting = "a".repeat(4096 - length - r#""more":"","#.len());
        assert!(with("more", json!(fitting)).is_ok());
        assert_eq!(with("more", json!(fitting + "a")), Err(Refusal::BadSection));
    }

    #[test]
    fn a_text_is_short_and_hides_nothing() {
        for (field, most) in [("name", 40), ("version", 20), ("by", 40), ("page", 200)] {
            assert!(with(field, json!("ก".repeat(most))).is_ok(), "{field}");
            for bad in [
                &*"ก".repeat(most + 1),
                "a\u{202e}b",
                "a\nb",
                "a\u{200b}",
                "ก\u{e48}\u{e48}\u{e48}\u{e48}\u{e48}\u{e48}",
            ] {
                assert_eq!(with(field, json!(bad)), Err(Refusal::BadSection), "{field}");
            }
        }
        for field in ["version", "by"] {
            assert_eq!(with(field, json!(" ")), Err(Refusal::BadSection), "{field}");
        }
        assert_eq!(with("page", json!("")).unwrap().page, "");
    }
}
