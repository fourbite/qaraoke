//! As much of WebSocket (RFC 6455) as a program on this computer needs: texts in both directions, and the signs that a
//! connection is alive or ends.

use std::{
    borrow::Cow,
    io::{self, Read, Write},
};

use base64::{Engine, prelude::BASE64_STANDARD};
use sha1_smol::Sha1;

/// The longest message from a program, in bytes, also when it comes in pieces.
const MOST: usize = 16 * 1024;

/// The longest frame that says something about the connection.
const MOST_CONTROL: u64 = 125;

const CONTINUED: u8 = 0;
const TEXT: u8 = 1;
const BINARY: u8 = 2;
const CLOSE: u8 = 8;
const PING: u8 = 9;
const PONG: u8 = 10;

/// Set on the last frame of a message.
const LAST: u8 = 0x80;
/// Set on each frame of a program, which has to hide what is in it from old routers.
const MASKED: u8 = 0x80;

/// The answer that shows that the server knows what a WebSocket is.
pub(crate) fn accept(key: &str) -> String {
    let digest = Sha1::from(format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11")).digest();
    BASE64_STANDARD.encode(digest.bytes())
}

/// Something that came in one frame.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Heard {
    Text(String),
    /// It wants to have this back.
    Ping(Vec<u8>),
    /// Nothing that needs an answer, such as the start of a longer text.
    Nothing,
    Close,
}

/// Why nothing more is read.
#[derive(Debug)]
pub(crate) enum End {
    Lost,
    /// It broke the rules. This is the number for that, with a reason for whoever made the program.
    Wrong(u16, Cow<'static, str>),
}

impl From<io::Error> for End {
    fn from(_: io::Error) -> Self {
        Self::Lost
    }
}

fn wrong(number: u16, reason: &'static str) -> End {
    End::Wrong(number, reason.into())
}

/// Reads what a program sends.
pub(crate) struct Reader<R> {
    from: R,
    /// The text so far, when it comes in pieces.
    text: Option<Vec<u8>>,
}

struct Head {
    is_last: bool,
    kind: u8,
    length: u64,
}

impl<R: Read> Reader<R> {
    pub fn new(from: R) -> Self {
        Self { from, text: None }
    }

    /// Waits for one frame.
    pub fn next(&mut self) -> Result<Heard, End> {
        let head = self.read_head()?;
        if head.kind < CLOSE {
            return self.read_text(&head);
        }
        if !head.is_last || head.length > MOST_CONTROL {
            return Err(wrong(1002, "a control frame is short and whole"));
        }
        let content = self.read_content(head.length)?;
        match head.kind {
            CLOSE => Ok(Heard::Close),
            PING => Ok(Heard::Ping(content)),
            PONG => Ok(Heard::Nothing),
            _ => Err(wrong(1002, "nobody knows this kind of frame")),
        }
    }

    fn read_bytes<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let mut bytes = [0; N];
        self.from.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    fn read_head(&mut self) -> Result<Head, End> {
        let [first, second] = self.read_bytes()?;
        if first & 0x70 != 0 {
            return Err(wrong(1002, "nobody asked for an extension"));
        }
        if second & MASKED == 0 {
            return Err(wrong(1002, "a program masks its frames"));
        }
        let length = match second & !MASKED {
            126 => u16::from_be_bytes(self.read_bytes()?).into(),
            127 => u64::from_be_bytes(self.read_bytes()?),
            length => length.into(),
        };
        Ok(Head {
            is_last: first & LAST != 0,
            kind: first & 0xF,
            length,
        })
    }

    /// The length has to be checked before.
    fn read_content(&mut self, length: u64) -> io::Result<Vec<u8>> {
        let mask: [u8; 4] = self.read_bytes()?;
        let mut content = vec![0; length as usize];
        self.from.read_exact(&mut content)?;
        let masked = content.iter_mut().zip(mask.iter().cycle());
        masked.for_each(|(byte, mask)| *byte ^= mask);
        Ok(content)
    }

    fn read_text(&mut self, head: &Head) -> Result<Heard, End> {
        let before = self.text.take();
        let mut text = match (head.kind, before) {
            (TEXT, None) => Vec::new(),
            (CONTINUED, Some(before)) => before,
            (BINARY, _) => return Err(wrong(1003, "a message is a text")),
            _ => return Err(wrong(1002, "a message begins once, and after the last one")),
        };
        if head.length > (MOST - text.len()) as u64 {
            return Err(wrong(1009, "a message has up to 16 KB"));
        }
        text.extend(self.read_content(head.length)?);
        if !head.is_last {
            self.text = Some(text);
            return Ok(Heard::Nothing);
        }
        let text = String::from_utf8(text);
        text.map(Heard::Text)
            .map_err(|_| wrong(1007, "a message is UTF-8"))
    }
}

pub(crate) fn write_text(to: &mut impl Write, text: &str) -> io::Result<()> {
    write(to, TEXT, text.as_bytes())
}

pub(crate) fn write_pong(to: &mut impl Write, content: &[u8]) -> io::Result<()> {
    write(to, PONG, content)
}

/// Says why the connection ends. A longer reason is cut off.
pub(crate) fn write_close(to: &mut impl Write, number: u16, reason: &str) -> io::Result<()> {
    let end = reason.floor_char_boundary(MOST_CONTROL as usize - 2);
    let content = [&number.to_be_bytes(), &reason.as_bytes()[..end]].concat();
    write(to, CLOSE, &content)
}

/// In one piece, so that it goes out at once.
fn write(to: &mut impl Write, kind: u8, content: &[u8]) -> io::Result<()> {
    let mut frame = vec![LAST | kind];
    let length = content.len();
    match length {
        ..126 => frame.push(length as u8),
        126..0x1_0000 => {
            frame.push(126);
            frame.extend((length as u16).to_be_bytes());
        }
        _ => {
            frame.push(127);
            frame.extend((length as u64).to_be_bytes());
        }
    }
    frame.extend(content);
    to.write_all(&frame)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// As a program writes it.
    pub fn frame(first: u8, content: &[u8]) -> Vec<u8> {
        let mut written = Vec::new();
        write(&mut written, 0, content).unwrap();
        let head = written.len() - content.len();
        let mask = [1, 2, 3, 250];
        written[0] = first;
        written[1] |= MASKED;
        let masked = content.iter().zip(mask.iter().cycle());
        let masked: Vec<_> = masked.map(|(byte, mask)| byte ^ mask).collect();
        [&written[..head], &mask, &masked].concat()
    }

    pub fn text_frame(text: &str) -> Vec<u8> {
        frame(LAST | TEXT, text.as_bytes())
    }

    /// All that is in these bytes, and the number for what is wrong in the end, or 0 when there is just no more.
    fn read(bytes: &[u8]) -> (Vec<Heard>, u16) {
        let mut reader = Reader::new(bytes);
        let mut all = Vec::new();
        loop {
            match reader.next() {
                Ok(heard) => all.push(heard),
                Err(End::Lost) => return (all, 0),
                Err(End::Wrong(number, _)) => return (all, number),
            }
        }
    }

    fn text(text: &str) -> Heard {
        Heard::Text(text.to_owned())
    }

    #[test]
    fn the_answer_is_the_one_of_the_standard() {
        assert_eq!(
            accept("dGhlIHNhbXBsZSBub25jZQ=="),
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
        );
    }

    #[test]
    fn texts_come_whole_or_in_pieces() {
        let long = "ก".repeat(100);
        for whole in ["", "ที่นี่", &long, &"a".repeat(MOST)] {
            assert_eq!(read(&text_frame(whole)), (vec![text(whole)], 0));
        }
        let (start, rest) = "ที่".as_bytes().split_at(4);
        let pieces = [
            frame(TEXT, start),
            frame(LAST | PING, b"a"),
            frame(CONTINUED, b""),
            frame(LAST | CONTINUED, rest),
            frame(LAST | PONG, b""),
            text_frame("b"),
            frame(LAST | CLOSE, &[3, 232]),
        ];
        let heard = [
            Heard::Nothing,
            Heard::Ping(b"a".to_vec()),
            Heard::Nothing,
            text("ที่"),
            Heard::Nothing,
            text("b"),
            Heard::Close,
        ];
        assert_eq!(read(&pieces.concat()), (heard.into(), 0));
    }

    #[test]
    fn what_breaks_the_rules_has_a_number() {
        let whole = text_frame("a");
        let mut unmasked = whole.clone();
        unmasked[1] &= !MASKED;
        let too_long = |kind, length: u64| {
            [&[kind, MASKED | 127][..], &length.to_be_bytes(), &[0; 4]].concat()
        };
        let half = vec![b'a'; MOST / 2];
        let halves = |last: &[u8]| {
            let all = [
                frame(TEXT, &half),
                frame(CONTINUED, &half),
                frame(LAST, last),
            ];
            read(&all.concat()).1
        };
        assert_eq!((halves(b""), halves(b"a")), (0, 1009));
        for (bytes, number) in [
            (unmasked, 1002),
            (frame(LAST | 0x40 | TEXT, b"a"), 1002),
            (frame(LAST | 0x10 | TEXT, b"a"), 1002),
            (frame(LAST | BINARY, b"a"), 1003),
            (frame(LAST | CONTINUED, b"a"), 1002),
            ([frame(TEXT, b"a"), whole].concat(), 1002),
            (frame(LAST | 3, b"a"), 1002),
            (frame(LAST | 11, b"a"), 1002),
            (frame(PING, b"a"), 1002),
            (frame(LAST | PING, &[0; 126]), 1002),
            (frame(LAST | TEXT, &[0xFF]), 1007),
            // Nothing of these is read, and no memory is taken for them.
            (too_long(LAST | TEXT, MOST as u64 + 1), 1009),
            (too_long(LAST | TEXT, u64::MAX), 1009),
            (too_long(LAST | CLOSE, u64::MAX), 1002),
        ] {
            assert_eq!(read(&bytes).1, number, "{bytes:?}");
        }
        assert_eq!(read(&frame(LAST | PING, &[0; 125])).1, 0);
    }

    #[test]
    fn what_is_cut_off_is_lost() {
        let whole = text_frame(&"a".repeat(200));
        for length in 0..whole.len() {
            assert_eq!(read(&whole[..length]), (Vec::new(), 0));
        }
    }

    #[test]
    fn a_frame_has_its_length_in_front() {
        let head = |length: usize| {
            let mut bytes = Vec::new();
            write_text(&mut bytes, &"a".repeat(length)).unwrap();
            bytes.truncate(bytes.len() - length);
            bytes
        };
        assert_eq!(head(125), [0x81, 125]);
        assert_eq!(head(126), [0x81, 126, 0, 126]);
        assert_eq!(head(0xFFFF), [0x81, 126, 0xFF, 0xFF]);
        assert_eq!(head(0x1_0000), [0x81, 127, 0, 0, 0, 0, 0, 1, 0, 0]);

        let mut bytes = Vec::new();
        write_pong(&mut bytes, b"a").unwrap();
        write_close(&mut bytes, 1008, "no").unwrap();
        assert_eq!(bytes, [0x8A, 1, b'a', 0x88, 4, 3, 240, b'n', b'o']);
        bytes.clear();
        // Each of these letters has three bytes, and 123 fit.
        write_close(&mut bytes, 1008, &"ก".repeat(50)).unwrap();
        assert_eq!((bytes.len(), bytes[1]), (127, 125));
        assert!(str::from_utf8(&bytes[4..]).is_ok());
    }
}
