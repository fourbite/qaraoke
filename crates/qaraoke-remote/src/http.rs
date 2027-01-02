//! As much of HTTP as the page on the phone needs: one request and one answer for each connection.

use std::{
    borrow::Cow,
    io::{self, Read, Write},
};

use serde_json::{Value, json};

/// The longest head of a request, in bytes. Browsers send about 1 KB.
const HEAD: usize = 8 * 1024;
const HEADERS: usize = 64;
/// The longest body, in bytes.
const BODY: usize = 1024;

pub(crate) struct Request {
    pub method: String,
    pub target: String,
    /// The names in lower case.
    headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    /// Reads until the end of one request. `None` when it is broken, too long, or cut off.
    pub fn read(from: &mut impl Read) -> Option<Self> {
        let mut bytes = Vec::new();
        let (mut request, head) = loop {
            read_some(from, &mut bytes, HEAD)?;
            if let Some(found) = read_head(&bytes).ok()? {
                break found;
            }
        };
        let length = request.body_length().filter(|length| *length <= BODY)?;
        while bytes.len() < head + length {
            read_some(from, &mut bytes, head + length)?;
        }
        request.body = bytes[head..head + length].to_vec();
        Some(request)
    }

    pub fn all(&self, name: &str) -> impl Iterator<Item = &str> {
        let found = self.headers.iter().filter(move |header| header.0 == name);
        found.map(|(_, value)| &**value)
    }

    /// The value of a header that is there once.
    pub fn only(&self, name: &str) -> Option<&str> {
        let mut values = self.all(name);
        values.next().filter(|_| values.next().is_none())
    }

    fn body_length(&self) -> Option<usize> {
        // No browser cuts something as short as this into chunks.
        if self.all("transfer-encoding").next().is_some() {
            return None;
        }
        match self.all("content-length").next() {
            None => Some(0),
            Some(_) => self.only("content-length")?.parse().ok(),
        }
    }

    #[cfg(test)]
    pub fn made(method: &str, target: &str, headers: &[(&str, &str)], body: &[u8]) -> Self {
        let owned = |(name, value): &(&str, &str)| ((*name).to_owned(), (*value).to_owned());
        Self {
            method: method.to_owned(),
            target: target.to_owned(),
            headers: headers.iter().map(owned).collect(),
            body: body.to_vec(),
        }
    }
}

/// Reads what is there, until there are `most` bytes. `None` when nothing more comes or fits.
fn read_some(from: &mut impl Read, bytes: &mut Vec<u8>, most: usize) -> Option<()> {
    let mut part = [0; 1024];
    let room = part.len().min(most - bytes.len());
    let count = from
        .read(&mut part[..room])
        .ok()
        .filter(|count| *count > 0)?;
    bytes.extend_from_slice(&part[..count]);
    Some(())
}

/// The request without its body, and where the body starts. `None` while the head has no end.
fn read_head(bytes: &[u8]) -> Result<Option<(Request, usize)>, httparse::Error> {
    let mut headers = [httparse::EMPTY_HEADER; HEADERS];
    let mut head = httparse::Request::new(&mut headers);
    let httparse::Status::Complete(length) = head.parse(bytes)? else {
        return Ok(None);
    };
    let owned = |header: &httparse::Header| {
        let value = String::from_utf8_lossy(header.value).into_owned();
        (header.name.to_ascii_lowercase(), value)
    };
    let request = Request {
        method: head.method.unwrap_or_default().to_owned(),
        target: head.path.unwrap_or_default().to_owned(),
        headers: head.headers.iter().map(owned).collect(),
        body: Vec::new(),
    };
    Ok(Some((request, length)))
}

/// Why a phone does not get what it asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// Also the answer to everybody without the code, whatever is wrong.
    NotFound,
    /// Not something that our page sends.
    Broken,
    /// Too many songs wait already.
    Songs,
    /// Too many requests.
    Often,
    /// Too many messages. So many seconds later there is room for one.
    Wait(u64),
    /// Too many phones.
    Phones,
    /// The app has no time.
    Busy,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Response {
    status: &'static str,
    /// The lines of the head that say what the body is.
    kind: &'static str,
    body: Cow<'static, [u8]>,
}

const JSON: &str = "Content-Type: application/json\r\nReferrer-Policy: no-referrer\r\n";

/// Every browser can unpack it, so it is there only packed. No other website may show it inside of its own page,
/// where somebody could be made to tap on it without seeing it. What the page may load is written in the page.
/// It has to tell its own server where a request comes from, which some browsers hide with `no-referrer`.
const PAGE: &str = "Content-Type: text/html; charset=utf-8\r\nContent-Encoding: gzip\r\n\
     Content-Security-Policy: frame-ancestors 'none'\r\nX-Frame-Options: DENY\r\n\
     Cross-Origin-Resource-Policy: same-origin\r\nReferrer-Policy: same-origin\r\n";

impl Response {
    pub fn new(body: &Value) -> Self {
        Self::json_with("200 OK", body)
    }

    /// The page for phones, which `phone/` in this repository makes.
    pub fn page() -> Self {
        Self {
            status: "200 OK",
            kind: PAGE,
            body: Cow::Borrowed(include_bytes!("page.html.gz")),
        }
    }

    fn json_with(status: &'static str, body: &Value) -> Self {
        Self {
            status,
            kind: JSON,
            body: Cow::Owned(body.to_string().into_bytes()),
        }
    }

    #[cfg(test)]
    pub fn json(&self) -> Value {
        assert_eq!(self.status, "200 OK");
        serde_json::from_slice(&self.body).unwrap()
    }

    pub fn write(&self, to: &mut impl Write) -> io::Result<()> {
        let Self { status, kind, body } = self;
        let length = body.len();
        let head = format!(
            "HTTP/1.1 {status}\r\n{kind}Content-Length: {length}\r\n\
             Cache-Control: no-store\r\n\
             X-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n"
        );
        to.write_all(&[head.as_bytes(), body].concat())
    }
}

impl From<Refusal> for Response {
    fn from(refusal: Refusal) -> Self {
        let (status, reason) = match refusal {
            Refusal::NotFound => ("404 Not Found", "not found"),
            Refusal::Broken => ("400 Bad Request", "broken"),
            Refusal::Songs => ("409 Conflict", "songs"),
            Refusal::Often => ("429 Too Many Requests", "often"),
            Refusal::Wait(_) => ("429 Too Many Requests", "wait"),
            Refusal::Phones => ("503 Service Unavailable", "phones"),
            Refusal::Busy => ("503 Service Unavailable", "busy"),
        };
        let mut body = json!({ "error": reason });
        if let Refusal::Wait(seconds) = refusal {
            body["seconds"] = seconds.into();
        }
        Self::json_with(status, &body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gives one byte at a time, as a very slow phone does.
    struct Slowly<'a>(&'a [u8]);

    impl Read for Slowly<'_> {
        fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
            let length = to.len().min(1);
            self.0.read(&mut to[..length])
        }
    }

    fn read(bytes: &[u8]) -> Option<Request> {
        let request = Request::read(&mut &*bytes);
        let slow = Request::read(&mut Slowly(bytes));
        assert_eq!(slow.is_some(), request.is_some());
        request
    }

    #[test]
    fn a_request_has_its_parts() {
        let request = read(
            b"POST /a?b HTTP/1.1\r\nHost: here\r\nX-Two: 1\r\nx-two: 2\r\nContent-Length: 3\r\n\r\nabcd",
        );
        let request = request.unwrap();
        assert_eq!(request.method, "POST");
        assert_eq!(request.target, "/a?b");
        assert_eq!(request.body, b"abc");
        assert_eq!(request.only("host"), Some("here"));
        assert_eq!(request.only("x-two"), None);
        assert_eq!(request.only("x-none"), None);
        assert_eq!(request.all("x-two").collect::<Vec<_>>(), ["1", "2"]);
        assert_eq!(read(b"GET / HTTP/1.1\r\n\r\n").unwrap().body, b"");
        let short = read(b"POST / HTTP/1.1\r\nContent-Length: 1\r\n\r\na");
        assert_eq!(short.unwrap().body, b"a");
    }

    #[test]
    fn broken_requests_are_none() {
        for bytes in [
            "",
            "GET",
            "GET / HTTP/1.1\r\n",
            "GET / HTTP/1.1\r\nHost: here\r\n",
            "GET / HTTP/9\r\n\r\n",
            "\0\0\0\0",
            "POST / HTTP/1.1\r\nContent-Length: 3\r\n\r\nab",
            "POST / HTTP/1.1\r\nContent-Length: -1\r\n\r\n",
            "POST / HTTP/1.1\r\nContent-Length: 99999999999999999999999\r\n\r\n",
            "POST / HTTP/1.1\r\nContent-Length: 1\r\nContent-Length: 1\r\n\r\na",
            "POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n",
        ] {
            assert!(read(bytes.as_bytes()).is_none(), "{bytes}");
        }
    }

    #[test]
    fn long_requests_are_none() {
        let with_head = |length: usize| {
            let rest = "GET / HTTP/1.1\r\nA: \r\n\r\n".len();
            format!("GET / HTTP/1.1\r\nA: {}\r\n\r\n", "a".repeat(length - rest))
        };
        assert!(read(with_head(8192).as_bytes()).is_some());
        assert!(read(with_head(8193).as_bytes()).is_none());

        let with_body = |length: usize| {
            let body = "a".repeat(length);
            format!("POST / HTTP/1.1\r\nContent-Length: {length}\r\n\r\n{body}")
        };
        assert_eq!(read(with_body(BODY).as_bytes()).unwrap().body.len(), BODY);
        assert!(read(with_body(BODY + 1).as_bytes()).is_none());

        let with_headers = |count| format!("GET / HTTP/1.1\r\n{}\r\n", "A: b\r\n".repeat(count));
        assert!(read(with_headers(HEADERS).as_bytes()).is_some());
        assert!(read(with_headers(HEADERS + 1).as_bytes()).is_none());
    }

    #[test]
    fn each_refusal_has_its_reason() {
        for (refusal, status, reason) in [
            (Refusal::NotFound, "404", "not found"),
            (Refusal::Broken, "400", "broken"),
            (Refusal::Songs, "409", "songs"),
            (Refusal::Often, "429", "often"),
            (Refusal::Phones, "503", "phones"),
            (Refusal::Busy, "503", "busy"),
        ] {
            let response = Response::from(refusal);
            assert!(response.status.starts_with(status), "{refusal:?}");
            let body = format!(r#"{{"error":"{reason}"}}"#);
            assert_eq!(*response.body, *body.as_bytes());
        }
        let response = Response::from(Refusal::Wait(4));
        assert!(response.status.starts_with("429"));
        assert_eq!(*response.body, *br#"{"error":"wait","seconds":4}"#);
    }

    #[test]
    fn an_answer_is_never_kept_or_guessed() {
        let mut bytes = Vec::new();
        let response = Response::new(&json!({ "title": "ที่นี่" }));
        response.write(&mut bytes).unwrap();
        let text = String::from_utf8(bytes).unwrap();
        let (head, body) = text.split_once("\r\n\r\n").unwrap();
        assert_eq!(body, r#"{"title":"ที่นี่"}"#);
        let mut lines = head.lines();
        assert_eq!(lines.next(), Some("HTTP/1.1 200 OK"));
        let lines: Vec<_> = lines.collect();
        assert!(lines.contains(&&*format!("Content-Length: {}", body.len())));
        assert!(lines.contains(&"Cache-Control: no-store"));
        assert!(lines.contains(&"X-Content-Type-Options: nosniff"));
        assert!(lines.contains(&"Connection: close"));
        assert!(lines.contains(&"Content-Type: application/json"));
        assert!(lines.contains(&"Referrer-Policy: no-referrer"));
        assert!(!head.contains("gzip"));
    }

    #[test]
    fn the_page_says_what_it_is_and_stays_out_of_frames() {
        let mut bytes = Vec::new();
        Response::page().write(&mut bytes).unwrap();
        let end = bytes.windows(4).position(|it| it == b"\r\n\r\n").unwrap();
        let lines: Vec<_> = str::from_utf8(&bytes[..end]).unwrap().lines().collect();
        assert_eq!(lines[0], "HTTP/1.1 200 OK");
        for line in [
            "Content-Type: text/html; charset=utf-8",
            "Content-Encoding: gzip",
            "Content-Security-Policy: frame-ancestors 'none'",
            "X-Frame-Options: DENY",
            "Cross-Origin-Resource-Policy: same-origin",
            "Referrer-Policy: same-origin",
            "Cache-Control: no-store",
            &format!("Content-Length: {}", bytes.len() - end - 4),
        ] {
            assert!(lines.contains(&line), "{line}");
        }
    }
}
