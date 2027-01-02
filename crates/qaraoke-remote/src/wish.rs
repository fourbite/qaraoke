//! What a phone can ask for. There is nothing else.

use serde_json::Value;

use crate::{
    http::{Refusal, Request},
    party::{Message, Sent},
};

/// The longest text to search for and the longest name, in characters. A Thai mark is one of its own.
const TEXT: usize = 100;
const NAME: usize = 40;
/// The same for a message.
const MESSAGE: usize = 80;
/// Each word of a search goes through all songs again.
const WORDS: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Wish {
    Search(String),
    Party(PartyWish),
}

/// What only the thread of the party can do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PartyWish {
    Queue,
    /// The number is one that a search gave.
    Add {
        song: usize,
        singer: String,
    },
    TakeBack(u64),
    Tell(Message),
}

/// The secret of a phone, which its page makes up. Whoever has it can take back the songs of the phone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Key(u128);

impl Key {
    pub fn read(request: &Request) -> Result<Self, Refusal> {
        let key = request.only("qaraoke-phone").unwrap_or_default();
        let is_whole = key.len() == 32 && key.bytes().all(|byte| byte.is_ascii_hexdigit());
        let key = u128::from_str_radix(key, 16).ok().filter(|_| is_whole);
        key.map(Self).ok_or(Refusal::Broken)
    }
}

impl Wish {
    /// `rest` is the address without the code in front.
    pub fn read(request: &Request, rest: &str) -> Result<Self, Refusal> {
        let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
        match (&*request.method, path) {
            ("GET", "api/songs") => read_search(query),
            ("GET", "api/queue") => Ok(Self::Party(PartyWish::Queue)),
            ("POST", "api/queue") => read_song(&request.body),
            ("POST", "api/messages") => read_message(&request.body),
            ("DELETE", _) => {
                let id = path
                    .strip_prefix("api/queue/")
                    .and_then(|id| id.parse().ok());
                id.map(PartyWish::TakeBack)
                    .map(Self::Party)
                    .ok_or(Refusal::NotFound)
            }
            _ => Err(Refusal::NotFound),
        }
    }

    /// How much work it is, next to looking at the queue. A search goes through all songs, and a change is
    /// written to the disk. A message is not, and all guests may send one at the same moment.
    pub fn cost(&self) -> u32 {
        match self {
            Self::Party(PartyWish::Queue) => 1,
            Self::Party(PartyWish::Tell(_)) => 2,
            Self::Search(_) => 4,
            Self::Party(PartyWish::Add { .. } | PartyWish::TakeBack(_)) => 10,
        }
    }
}

fn read_search(query: &str) -> Result<Wish, Refusal> {
    let mut texts = query.split('&').filter_map(|it| it.strip_prefix("search="));
    let text = decode(texts.next().unwrap_or_default()).filter(|text| fits(text, TEXT));
    let text = text.ok_or(Refusal::Broken)?;
    let words: Vec<_> = text.split_whitespace().take(WORDS).collect();
    Ok(Wish::Search(words.join(" ")))
}

fn read_song(body: &[u8]) -> Result<Wish, Refusal> {
    let body: Value = serde_json::from_slice(body).map_err(|_| Refusal::Broken)?;
    let song = body["song"].as_u64().and_then(|song| song.try_into().ok());
    let singer = body["singer"]
        .as_str()
        .and_then(|name| read_line(name, NAME));
    let (song, singer) = song.zip(singer).ok_or(Refusal::Broken)?;
    Ok(Wish::Party(PartyWish::Add { song, singer }))
}

/// Something that a guest sends to a panel: the name of a button or a text, and never both.
fn read_message(body: &[u8]) -> Result<Wish, Refusal> {
    let body: Value = serde_json::from_slice(body).map_err(|_| Refusal::Broken)?;
    let what = match (body["button"].as_str(), body["text"].as_str()) {
        (Some(button), None) => Some(Sent::Button(button.to_owned())),
        (None, Some(text)) => read_line(text, MESSAGE).map(Sent::Text),
        _ => None,
    };
    let name = body["name"].as_str().and_then(|name| read_line(name, NAME));
    let message = body["to"].as_u64().zip(name).zip(what);
    let ((to, name), what) = message.ok_or(Refusal::Broken)?;
    Ok(Wish::Party(PartyWish::Tell(Message { to, name, what })))
}

/// One line for the screen, without the signs that nobody can see.
fn read_line(text: &str, most: usize) -> Option<String> {
    let seen: String = text.chars().filter(|c| !is_hidden(*c)).collect();
    // Without a picture in front, the sign for its colour looks like nothing too.
    let words = seen
        .split_whitespace()
        .map(|word| word.trim_start_matches(is_colour))
        .filter(|word| !word.is_empty());
    let line = words.collect::<Vec<_>>().join(" ");
    (!line.is_empty() && fits(&line, most)).then_some(line)
}

/// Whether a sign takes no place, turns around the text behind it, or is a letter that looks like nothing. `singers.rs` in
/// the library has the same list, and a sign that is new here has to go in there too.
fn is_hidden(c: char) -> bool {
    !c.is_whitespace() && c.is_control()
        || matches!(
            c,
            '\u{ad}'
                | '\u{34f}'
                | '\u{61c}'
                | '\u{115f}'..='\u{1160}'
                | '\u{17b4}'..='\u{17b5}'
                | '\u{180b}'..='\u{180f}'
                | '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{2800}'
                | '\u{3164}'
                | '\u{feff}'
                | '\u{ffa0}'
                | '\u{fff0}'..='\u{fffc}'
                | '\u{1bca0}'..='\u{1bca3}'
                | '\u{1d173}'..='\u{1d17a}'
                | '\u{e0000}'..='\u{e0fff}'
        )
}

/// Whether a sign only says how the picture in front of it looks. `singers.rs` in the library has the same ones.
fn is_colour(c: char) -> bool {
    matches!(c, '\u{fe00}'..='\u{fe0f}')
}

fn fits(text: &str, most: usize) -> bool {
    text.chars().nth(most).is_none()
}

/// Undoes what a browser does to a text in an address.
fn decode(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&first, after)) = rest.split_first() {
        rest = after;
        bytes.push(match first {
            b'+' => b' ',
            b'%' => {
                let (digits, after) = rest.split_first_chunk::<2>()?;
                rest = after;
                hex(digits[0])? * 16 + hex(digits[1])?
            }
            other => other,
        });
    }
    String::from_utf8(bytes).ok()
}

fn hex(digit: u8) -> Option<u8> {
    let digit = char::from(digit).to_digit(16)?;
    digit.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(method: &str, rest: &str, body: &str) -> Result<Wish, Refusal> {
        Wish::read(&Request::made(method, "", &[], body.as_bytes()), rest)
    }

    fn search(text: &str) -> Result<Wish, Refusal> {
        Ok(Wish::Search(text.to_owned()))
    }

    #[test]
    fn there_are_five_wishes() {
        assert_eq!(read("GET", "api/songs?search=a", ""), search("a"));
        assert_eq!(read("GET", "api/songs", ""), search(""));
        let queue = Ok(Wish::Party(PartyWish::Queue));
        assert_eq!(read("GET", "api/queue", ""), queue);
        assert_eq!(read("GET", "api/queue?now=1", ""), queue);
        let add = Wish::Party(PartyWish::Add {
            song: 7,
            singer: "พี่เอ".to_owned(),
        });
        let body = r#"{"song": 7, "singer": "พี่เอ"}"#;
        assert_eq!(read("POST", "api/queue", body), Ok(add));
        let take_back = Wish::Party(PartyWish::TakeBack(12));
        assert_eq!(read("DELETE", "api/queue/12", ""), Ok(take_back));
        for (method, rest) in [
            ("GET", ""),
            ("GET", "api"),
            ("GET", "api/songs/"),
            ("GET", "api/settings"),
            ("GET", "../library.db"),
            ("GET", "api/queue/12"),
            ("HEAD", "api/queue"),
            ("OPTIONS", "api/queue"),
            ("PUT", "api/queue"),
            ("POST", "api/songs"),
            ("GET", "api/messages"),
            ("POST", "api/messages/1"),
            ("DELETE", "api/queue"),
            ("DELETE", "api/queue/"),
            ("DELETE", "api/queue/-1"),
            ("DELETE", "api/queue/1/2"),
            ("DELETE", "api/queue/18446744073709551616"),
        ] {
            assert_eq!(read(method, rest, body), Err(Refusal::NotFound), "{rest}");
        }
    }

    #[test]
    fn a_search_is_decoded() {
        let read = |text: &str| read("GET", &format!("api/songs?search={text}"), "");
        assert_eq!(read("la+la%20LA"), search("la la LA"));
        assert_eq!(read("%E0%B8%A3%E0%B8%b1%E0%B8%81&search=b"), search("รัก"));
        assert_eq!(read("%2B%26"), search("+&"));
        for broken in ["%", "%2", "%zz", "%+1", "%E0%B8", "%ff"] {
            assert_eq!(read(broken), Err(Refusal::Broken), "{broken}");
        }
    }

    #[test]
    fn a_search_has_a_limit() {
        let read = |text: &str| read("GET", &format!("api/songs?search={text}"), "");
        let long = "%E0%B8%A3".repeat(100);
        assert_eq!(read(&long), search(&"ร".repeat(100)));
        assert_eq!(read(&(long + "a")), Err(Refusal::Broken));
        assert_eq!(read("1+2+3++4+5+6+7+8+9"), search("1 2 3 4 5 6 7 8"));
    }

    #[test]
    fn a_name_is_what_people_see() {
        let name = |name: &str| read_line(name, NAME);
        assert_eq!(name("  P'Aek \t\n Jr "), Some("P'Aek Jr".to_owned()));
        assert_eq!(
            name("A\u{202e}b\u{0}\u{200b}c\u{feff}"),
            Some("Abc".to_owned())
        );
        assert_eq!(name("ก๋วยเตี๋ยว"), Some("ก๋วยเตี๋ยว".to_owned()));
        assert_eq!(name(""), None);
        assert_eq!(name(" \u{200b}\u{2066} "), None);
        for hidden in [
            '\u{ad}',
            '\u{34f}',
            '\u{61c}',
            '\u{115f}',
            '\u{1160}',
            '\u{17b4}',
            '\u{180e}',
            '\u{2800}',
            '\u{3164}',
            '\u{ffa0}',
            '\u{fff0}',
            '\u{fff8}',
            '\u{fffa}',
            '\u{fffc}',
            '\u{1bca0}',
            '\u{1bca3}',
            '\u{1d173}',
            '\u{1d17a}',
            '\u{e0041}',
        ] {
            let code = u32::from(hidden);
            assert_eq!(name(&hidden.to_string()), None, "{code:x}");
            assert_eq!(
                name(&format!("A{hidden}b")),
                Some("Ab".to_owned()),
                "{code:x}"
            );
        }
        // Letters next to these stay, and so does a picture with its colour.
        assert_eq!(
            name("ㅎ\u{2764}\u{fe0f}"),
            Some("ㅎ\u{2764}\u{fe0f}".to_owned())
        );
        for seen in ["\u{fffd}", "\u{1bc9f}", "\u{1d172}", "\u{1d17b}"] {
            assert_eq!(name(seen), Some(seen.to_owned()), "{seen:?}");
        }
        assert_eq!(name(&"น้".repeat(20)), Some("น้".repeat(20)));
        assert_eq!(name(&"a".repeat(41)), None);
    }

    #[test]
    fn a_colour_sign_needs_a_picture_in_front_of_it() {
        for alone in [
            "\u{fe00}",
            "\u{fe0e}",
            "\u{fe0f}",
            " \u{fe0f}\u{fe0f} \u{fe00} ",
            "\u{200b}\u{fe0f}",
        ] {
            assert_eq!(read_line(alone, NAME), None, "{alone:?}");
        }
        for (text, seen) in [
            ("\u{fe0f}A \u{fe0f} b", "A b"),
            ("\u{fdff}", "\u{fdff}"),
            ("\u{fe10}", "\u{fe10}"),
            ("\u{2764}\u{fe0f}", "\u{2764}\u{fe0f}"),
            ("Bo \u{2764}\u{fe0e} b", "Bo \u{2764}\u{fe0e} b"),
        ] {
            assert_eq!(read_line(text, NAME).as_deref(), Some(seen), "{text:?}");
        }
    }

    #[test]
    fn a_message_is_a_button_or_one_line_of_text() {
        let read = |body: &str| read("POST", "api/messages", body);
        let sent = |what| {
            let name = "พี่เอ".to_owned();
            Ok(Wish::Party(PartyWish::Tell(Message { to: 3, name, what })))
        };
        let text = |text: &str| read(&format!(r#"{{"to": 3, "name": " พี่เอ", "text": "{text}"}}"#));
        assert_eq!(
            read(r#"{"to": 3, "name": "พี่เอ", "button": "ส้ม"}"#),
            sent(Sent::Button("ส้ม".to_owned()))
        );
        for (written, seen) in [
            (r" สุขสันต์\n\tวันเกิด  นะ ", "สุขสันต์ วันเกิด นะ"),
            (r"a\u202eb\u200b\u2028c\u0000", "abc"),
            ("<b>&amp;", "<b>&amp;"),
        ] {
            assert_eq!(
                text(written),
                sent(Sent::Text(seen.to_owned())),
                "{written}"
            );
        }
        let long = "ก".repeat(80);
        assert_eq!(text(&long), sent(Sent::Text(long.clone())));
        let broken = Err(Refusal::Broken);
        assert_eq!(text(&(long + "a")), broken);
        assert_eq!(text(r"\u202e \u200b"), broken);
        for body in [
            "{",
            r#"{"to": 3, "name": "A"}"#,
            r#"{"to": 3, "name": "A", "button": "a", "text": "b"}"#,
            r#"{"to": 3, "name": "A", "button": 1}"#,
            r#"{"to": 3, "text": "a"}"#,
            r#"{"to": 3, "name": "", "text": "a"}"#,
            r#"{"to": -1, "name": "A", "text": "a"}"#,
            r#"{"name": "A", "text": "a"}"#,
        ] {
            assert_eq!(read(body), broken, "{body}");
        }
    }

    #[test]
    fn a_broken_song_is_refused() {
        for body in [
            "",
            "{",
            "[]",
            "null",
            r#"{"song": 1}"#,
            r#"{"singer": "A"}"#,
            r#"{"song": "1", "singer": "A"}"#,
            r#"{"song": -1, "singer": "A"}"#,
            r#"{"song": 1.5, "singer": "A"}"#,
            r#"{"song": 1, "singer": ""}"#,
            r#"{"song": 1, "singer": 2}"#,
            &"[".repeat(1024),
        ] {
            assert_eq!(
                read("POST", "api/queue", body),
                Err(Refusal::Broken),
                "{body}"
            );
        }
    }

    #[test]
    fn a_key_is_whole() {
        let key = |headers: &[_]| Key::read(&Request::made("GET", "", headers, b""));
        let right = "0123456789abcdef0123456789ABCDEF";
        let expected = 0x0123_4567_89ab_cdef_0123_4567_89ab_cdef;
        assert_eq!(key(&[("qaraoke-phone", right)]), Ok(Key(expected)));
        let broken = Err(Refusal::Broken);
        assert_eq!(key(&[]), broken);
        assert_eq!(key(&[("qaraoke-phone", right); 2]), broken);
        for wrong in [
            &right[1..],
            &format!("{right}0"),
            &format!("+{}", &right[1..]),
            "",
        ] {
            assert_eq!(key(&[("qaraoke-phone", wrong)]), broken, "{wrong}");
        }
    }

    #[test]
    fn more_work_costs_more() {
        let costs = ["GET api/queue", "GET api/songs", "DELETE api/queue/1"].map(|line| {
            let (method, rest) = line.split_once(' ').unwrap();
            read(method, rest, "").unwrap().cost()
        });
        assert_eq!(costs, [1, 4, 10]);
        let message = r#"{"to": 1, "name": "A", "button": "a"}"#;
        let message = read("POST", "api/messages", message).unwrap();
        assert_eq!(message.cost(), 2);
    }
}
