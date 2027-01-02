//! Sends broken and hostile requests made at random. Any answer is fine, a panic or a hang is not.

use std::{
    io::Write,
    net::{Ipv4Addr, Shutdown},
    time::{Duration, Instant},
};

use fastrand::Rng;

use crate::{
    code::Code,
    door::{Door, Visit},
    guests::{Guest, Guests},
    http::{Refusal, Request, Response},
    party::Panel,
    test_party::TestParty,
    tests::{ask, connect, open, parts, read_bytes},
    wish::{Key, Wish},
};

const TIME: Duration = Duration::from_secs(1);
const HOST: &str = "192.168.1.5:5272";

#[test]
fn random_requests_never_panic() {
    let start = Instant::now();
    let mut answered = 0;
    // Each case depends on its number only, so that a failure can be repeated.
    let mut case = 0;
    while start.elapsed() < TIME {
        let result = std::panic::catch_unwind(|| run_case(case));
        answered += result.unwrap_or_else(|_| panic!("case {case} failed"));
        case += 1;
    }
    // Most of the changes are small, so that some requests get past the door.
    assert!(answered > case, "only {answered} answers in {case} cases");
}

/// The same through a real connection. After all of them, the server still answers.
#[test]
fn random_requests_leave_the_server_running() {
    let (remote, party) = open(5);
    let (host, code) = parts(&remote);
    let mut random = Rng::with_seed(1);
    for _ in 0..60 {
        let request = damage(request(&host, &code, &mut random), &mut random);
        let mut stream = connect(&host);
        // The server may close it before it has everything.
        let _ = stream.write_all(&request);
        let _ = stream.shutdown(Shutdown::Write);
        read_bytes(&mut stream);
    }
    assert!(party.lock().unwrap().titles().len() <= 3);
    // Some of them may have been good enough to use up what this address may ask.
    let (status, _) = ask(&remote, 1, "GET queue", "");
    assert!(matches!(&*status, "200" | "429"), "{status}");
}

/// Sends some requests to one party, and gives how many were granted.
fn run_case(case: u64) -> u64 {
    let mut random = Rng::with_seed(case);
    let code = Code::new().unwrap();
    let door = Door::new(HOST.parse().unwrap(), code);
    let (mut guests, mut party) = (Guests::default(), TestParty::new(5));
    party.panels = vec![Panel {
        id: 1,
        write: true,
        ..Panel::default()
    }];
    let mut granted = 0;
    for _ in 0..20 {
        let bytes = damage(request(HOST, &code.to_string(), &mut random), &mut random);
        let before = (party.titles().len(), party.told.len());
        let Ok(response) = answer(&bytes, &door, &mut guests, &mut party) else {
            let after = (party.titles().len(), party.told.len());
            assert_eq!(after, before, "a refusal changed something");
            continue;
        };
        granted += 1;
        if response != Response::page() {
            assert!(!response.json().to_string().contains("secret"));
        }
        assert!(party.titles().len() <= 6);
        // There are two addresses, and no five seconds.
        assert!(party.told.len() <= 2);
    }
    granted
}

fn answer(
    bytes: &[u8],
    door: &Door,
    guests: &mut Guests,
    party: &mut TestParty,
) -> Result<Response, Refusal> {
    let request = Request::read(&mut &*bytes).ok_or(Refusal::NotFound)?;
    let Visit::Party(rest) = door.let_in(&request).ok_or(Refusal::NotFound)? else {
        return Ok(Response::page());
    };
    let guest = Guest {
        key: Key::read(&request)?,
        address: Ipv4Addr::new(192, 168, 1, request.body.len() as u8 % 2),
    };
    match Wish::read(&request, rest)? {
        Wish::Search(text) => Ok(guests.show_songs(&party.search(&text))),
        Wish::Party(wish) => guests.grant(&wish, guest, Instant::now(), party),
    }
}

fn request(host: &str, code: &str, random: &mut Rng) -> Vec<u8> {
    let number = random.u8(..6);
    let (line, body) = match random.u8(..5) {
        0 => ("GET", format!("songs?search=Song+%3{number}")),
        1 => ("GET", "queue".to_owned()),
        2 => ("DELETE", format!("queue/{number}")),
        3 => ("POST", "messages".to_owned()),
        _ => ("POST", "queue".to_owned()),
    };
    let song = format!(r#"{{"song": {number}, "singer": "พี่เอ"}}"#);
    let message = format!(r#"{{"to": {number}, "name": "พี่เอ", "text": "hello"}}"#);
    let song = match (line, &*body) {
        ("POST", "queue") => &*song,
        ("POST", _) => &*message,
        _ => "",
    };
    let (key, length) = (random.u8(..2), song.len());
    let text = format!(
        "{line} /{code}/api/{body} HTTP/1.1\r\nHost: {host}\r\n\
         Origin: http://{host}\r\nQaraoke-Phone: {key:032x}\r\n\
         Content-Length: {length}\r\n\r\n{song}"
    );
    text.into_bytes()
}

fn damage(mut bytes: Vec<u8>, random: &mut Rng) -> Vec<u8> {
    for _ in 0..random.usize(..3) {
        let at = random.usize(..=bytes.len());
        let length = random.usize(..20).min(bytes.len() - at);
        match random.u8(..8) {
            0 => bytes.truncate(at),
            1 => drop(bytes.drain(at..at + length)),
            2 => bytes.extend_from_within(at..at + length),
            3 => random.fill(&mut bytes[at..at + length]),
            // A digit for another one gets further than most other changes.
            4 => {
                let digits = bytes.iter_mut().filter(|byte| byte.is_ascii_digit());
                if let Some(digit) = random.choice(digits.collect::<Vec<_>>()) {
                    *digit = random.digit(10) as u8;
                }
            }
            _ => {
                if let Some(byte) = bytes.get_mut(at) {
                    *byte = random.u8(..);
                }
            }
        }
    }
    bytes
}
