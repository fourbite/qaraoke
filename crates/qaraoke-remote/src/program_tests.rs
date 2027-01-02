//! Programs as they are seen from outside, with real connections on this computer. The app is the other end of each.

use std::{
    io::{Read, Write},
    net::TcpStream,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver},
    },
    thread,
    time::{Duration, Instant},
};

use fastrand::Rng;
use qaraoke_plugins::script::{Act, Event, Script, What};
use serde_json::{Value, json};

use crate::{
    ProgramCode, Programs,
    random_tests::damage,
    tests::{connect, read, read_bytes},
    websocket::tests::{frame, text_frame},
};

const LONG: Duration = Duration::from_secs(8);

struct App {
    programs: Programs,
    code: ProgramCode,
    /// Each program that came in.
    joined: Receiver<Script>,
    news: Arc<AtomicUsize>,
}

fn open() -> App {
    open_with(LONG)
}

fn open_with(patience: Duration) -> App {
    let code = ProgramCode::new().unwrap();
    let (sender, joined) = mpsc::channel();
    let news = Arc::new(AtomicUsize::new(0));
    let count = news.clone();
    let programs = Programs::start_with(0, code, patience, move || {
        let count = count.clone();
        let (script, outside) = Script::outside(move || _ = count.fetch_add(1, Ordering::SeqCst));
        let _ = sender.send(script);
        outside
    });
    App {
        programs: programs.unwrap(),
        code,
        joined,
        news,
    }
}

impl App {
    fn host(&self) -> String {
        let address = self.programs.address();
        address.strip_prefix("ws://").unwrap().to_owned()
    }

    fn greeting(&self) -> String {
        greeting(&self.host(), &self.code.to_string())
    }

    /// A program that is in, and the end of it that the app has.
    fn join(&self) -> (TcpStream, Script) {
        let mut stream = connect(&self.host());
        stream.write_all(self.greeting().as_bytes()).unwrap();
        let head = read_head(&mut stream);
        assert!(head.starts_with("HTTP/1.1 101 "), "{head}");
        (stream, self.joined.recv_timeout(LONG).unwrap())
    }

    /// The whole answer to somebody who does not come in.
    fn refusal(&self, request: &str) -> String {
        let mut stream = connect(&self.host());
        stream.write_all(request.as_bytes()).unwrap();
        read(&mut stream)
    }
}

/// What a browser sends for `new WebSocket(address, ["qaraoke.v1", code])`.
fn greeting(host: &str, code: &str) -> String {
    format!(
        "GET / HTTP/1.1\r\nHost: {host}\r\nOrigin: null\r\nConnection: keep-alive, Upgrade\r\n\
         Upgrade: websocket\r\nSec-WebSocket-Version: 13\r\n\
         Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
         Sec-WebSocket-Protocol: qaraoke.v1, {code}\r\n\r\n"
    )
}

fn read_head(stream: &mut TcpStream) -> String {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut byte = [0];
        stream.read_exact(&mut byte).unwrap();
        head.extend(byte);
    }
    String::from_utf8(head).unwrap()
}

/// The kind and the content of the next frame.
fn read_frame(stream: &mut TcpStream) -> (u8, Vec<u8>) {
    let mut head = [0; 2];
    stream.read_exact(&mut head).unwrap();
    let length = match head[1] {
        126 => {
            let mut length = [0; 2];
            stream.read_exact(&mut length).unwrap();
            u16::from_be_bytes(length).into()
        }
        length => usize::from(length),
    };
    let mut content = vec![0; length];
    stream.read_exact(&mut content).unwrap();
    (head[0] & 0xF, content)
}

fn hear(stream: &mut TcpStream) -> Value {
    let (kind, content) = read_frame(stream);
    assert_eq!(kind, 1);
    serde_json::from_slice(&content).unwrap()
}

/// The number and the reason with which the connection ends.
fn read_end(stream: &mut TcpStream) -> (u16, String) {
    let (kind, content) = read_frame(stream);
    assert_eq!(kind, 8);
    let (number, reason) = content.split_at(2);
    assert!(read_bytes(stream).is_empty());
    let number = u16::from_be_bytes(number.try_into().unwrap());
    (number, String::from_utf8(reason.to_vec()).unwrap())
}

fn say(stream: &mut TcpStream, what: &Value) {
    stream.write_all(&text_frame(&what.to_string())).unwrap();
}

fn happens(what: What) -> Event {
    let (at, now) = (Duration::from_secs(1), Duration::from_secs(2));
    Event { at, now, what }
}

fn key(key: &str) -> Event {
    let key = key.to_owned();
    happens(What::Key { key })
}

#[track_caller]
fn wait(is_done: impl Fn() -> bool) {
    let start = Instant::now();
    while !is_done() {
        assert!(start.elapsed() < LONG, "nothing happens");
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_program_hears_and_says_what_a_script_does() {
    let app = open();
    let (mut stream, script) = app.join();
    script.tell(happens(What::Pause));
    assert_eq!(
        hear(&mut stream),
        json!({"what": "pause", "at": 1000, "now": 2000})
    );
    say(&mut stream, &json!({"do": [{"say": "สวัสดี"}]}));
    wait(|| app.news.load(Ordering::SeqCst) > 0);
    assert_eq!(script.take_asks().acts, [Act::Say("สวัสดี".to_owned())]);

    // It wants to know whether the server is still there, and ends the connection.
    stream.write_all(&frame(0x89, b"there?")).unwrap();
    assert_eq!(read_frame(&mut stream), (10, b"there?".to_vec()));
    assert!(!script.is_gone());
    stream.write_all(&frame(0x88, &[3, 232])).unwrap();
    assert_eq!(read_end(&mut stream), (1000, String::new()));
    wait(|| script.is_gone());
}

#[test]
fn a_program_is_gone_when_its_connection_is() {
    let app = open();
    let (stream, script) = app.join();
    let before = app.news.load(Ordering::SeqCst);
    drop(stream);
    wait(|| script.is_gone() && app.news.load(Ordering::SeqCst) > before);
}

#[test]
fn a_wrong_message_ends_the_connection_and_says_why() {
    let app = open();
    for (bytes, number, reason) in [
        (text_frame("no"), 1008, "this is not JSON"),
        (
            text_frame(r#"{"do": [{"next": 1}]}"#),
            1008,
            "next is not true or false",
        ),
        (frame(0x82, b"{}"), 1003, "a message is a text"),
    ] {
        let (mut stream, script) = app.join();
        stream.write_all(&bytes).unwrap();
        assert_eq!(read_end(&mut stream), (number, reason.to_owned()));
        wait(|| script.is_gone());
    }
}

#[test]
fn the_greeting_has_the_answer_of_the_standard_and_not_the_code() {
    let app = open();
    let mut stream = connect(&app.host());
    stream.write_all(app.greeting().as_bytes()).unwrap();
    let head = read_head(&mut stream);
    let lines: Vec<_> = head.lines().collect();
    assert_eq!(
        lines,
        [
            "HTTP/1.1 101 Switching Protocols",
            "Upgrade: websocket",
            "Connection: Upgrade",
            "Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=",
            "Sec-WebSocket-Protocol: qaraoke.v1",
            "",
        ]
    );
    assert!(!app.programs.address().contains(&app.code.to_string()));
    assert!(app.programs.address().starts_with("ws://127.0.0.1:"));
}

#[test]
fn everybody_else_gets_the_same_answer() {
    let app = open();
    let (host, code) = (app.host(), app.code.to_string());
    let good = app.greeting();
    let other = ProgramCode::new().unwrap().to_string();
    let expected = app.refusal(&greeting(&host, &other));
    assert!(
        expected.starts_with("HTTP/1.1 404 Not Found\r\n"),
        "{expected}"
    );
    assert!(expected.ends_with(r#"{"error":"not found"}"#));
    let without_code = good.replace(&format!(", {code}"), "");
    for request in [
        "no request\r\n\r\n".to_owned(),
        "GET / HTTP/1.1\r\n\r\n".to_owned(),
        format!("GET /{code}/ HTTP/1.1\r\nHost: {host}\r\n\r\n"),
        without_code.replace("GET / ", &format!("GET /?code={code} ")),
        without_code.replace("GET / ", &format!("GET /{code} ")),
        greeting(&host, &code[1..]),
        greeting(&host, &format!("{code}0")),
        greeting(&host, &format!("+{}", &code[1..])),
        good.replace("GET / ", "GET /a "),
        good.replace("GET / ", "POST / "),
        good.replace("qaraoke.v1", "qaraoke.v2"),
        good.replace("Version: 13", "Version: 8"),
        good.replace("Upgrade: websocket", "Upgrade: h2c"),
        good.replace("keep-alive, Upgrade", "keep-alive"),
        good.replace("Sec-WebSocket-Key", "Key"),
        without_code,
    ] {
        assert_eq!(app.refusal(&request), expected, "{request}");
    }
    assert!(app.joined.try_recv().is_err());
    // The same words in another way, as other programs write them.
    let good = good.replace("qaraoke.v1, ", "qaraoke.v1\r\nsec-websocket-protocol:");
    let good = good.replace("websocket\r\n", "WebSocket\r\n");
    let mut stream = connect(&host);
    stream.write_all(good.as_bytes()).unwrap();
    assert!(read_head(&mut stream).starts_with("HTTP/1.1 101 "));
}

#[test]
fn a_code_has_128_bits_and_can_be_written_down() {
    let codes = [(); 2].map(|()| ProgramCode::new().unwrap());
    assert!(codes[0] != codes[1]);
    let text = codes[0].to_string();
    assert_eq!(text.len(), 32);
    assert!(ProgramCode::read(&text) == Some(codes[0]));
    let small = ProgramCode::read(&format!("{:032x}", 10)).unwrap();
    assert_eq!(small.to_string(), "0000000000000000000000000000000a");
    for wrong in ["", "a", &format!("{text}0"), &format!("+{}", &text[1..])] {
        assert!(ProgramCode::read(wrong).is_none(), "{wrong}");
    }
}

#[test]
fn a_new_code_keeps_the_one_before_out() {
    let app = open();
    let new = ProgramCode::new().unwrap();
    app.programs.change_code(new);
    assert!(app.refusal(&app.greeting()).starts_with("HTTP/1.1 404 "));
    let app = App { code: new, ..app };
    let (mut stream, script) = app.join();
    // The app lets go of it.
    drop(script);
    assert!(read_bytes(&mut stream).is_empty());
}

#[test]
fn nobody_comes_in_after_the_end() {
    let app = open();
    let (mut stream, script) = app.join();
    let host = app.host();
    app.programs.close();
    // The port may be open for a moment.
    if let Ok(mut late) = TcpStream::connect(&host) {
        let _ = late.write_all(app.greeting().as_bytes());
        let mut answer = String::new();
        let _ = late.read_to_string(&mut answer);
        assert!(!answer.contains("101"), "{answer}");
    }
    drop(app.programs);
    assert!(TcpStream::connect(&host).is_err());
    assert!(app.joined.try_recv().is_err());
    // One that is in stays until the app lets go of it.
    script.tell(happens(What::Play));
    assert_eq!(hear(&mut stream)["what"], "play");
}

#[test]
fn a_port_that_is_taken_is_an_error() {
    let app = open();
    let port = app.host().rsplit_once(':').unwrap().1.parse().unwrap();
    let (script, outside) = Script::outside(|| {});
    drop((script, outside));
    let again = Programs::start(port, app.code, || unreachable!());
    assert!(again.is_err());
}

#[test]
fn eight_programs_can_be_in_and_keep_nobody_from_asking() {
    let app = open();
    let mut inside: Vec<_> = (0..8).map(|_| app.join()).collect();
    assert!(app.refusal(&app.greeting()).starts_with("HTTP/1.1 503 "));
    assert!(
        app.refusal("GET / HTTP/1.1\r\n\r\n")
            .starts_with("HTTP/1.1 404 ")
    );
    inside.pop();
    // Its place is free a moment later.
    let host = app.host();
    let start = Instant::now();
    loop {
        let mut stream = connect(&host);
        stream.write_all(app.greeting().as_bytes()).unwrap();
        if read_head(&mut stream).starts_with("HTTP/1.1 101 ") {
            break;
        }
        assert!(start.elapsed() < LONG);
    }
}

#[test]
fn somebody_who_says_nothing_is_cut_off() {
    let app = open_with(Duration::from_millis(50));
    let mut stream = connect(&app.host());
    assert!(read(&mut stream).starts_with("HTTP/1.1 404 "));
    // One that is in can be silent for as long as it likes.
    let (mut stream, script) = app.join();
    thread::sleep(Duration::from_millis(150));
    script.tell(key("F1"));
    assert_eq!(hear(&mut stream)["key"], "F1");
}

#[test]
fn a_program_that_reads_nothing_holds_up_nobody() {
    let app = open();
    let (deaf, of_deaf) = app.join();
    let (mut other, of_other) = app.join();
    // More than the system keeps for a connection.
    let long = "a".repeat(100_000);
    let start = Instant::now();
    for _ in 0..400 {
        of_deaf.tell(key(&long));
    }
    // Once it takes no more, what comes is lost.
    wait(|| {
        of_deaf.tell(key(&long));
        !of_deaf.is_idle()
    });
    of_other.tell(key("F2"));
    assert_eq!(hear(&mut other)["key"], "F2");
    assert!(start.elapsed() < LONG);
    // Letting go of it does not wait either, and the connection ends.
    let start = Instant::now();
    drop(of_deaf);
    assert!(start.elapsed() < Duration::from_secs(1));
    drop(deaf);
}

/// Any answer is fine, a panic or a hang is not.
#[test]
fn random_programs_leave_the_server_running() {
    let app = open();
    let mut random = Rng::with_seed(1);
    for case in 0..80 {
        let mut stream = connect(&app.host());
        let messages = [
            json!({"do": [{"add": 1}, {"move": 2, "to": 0}, {"key": 3}], "keys": ["F1"]}),
            json!({"do": [{"search": "รัก"}], "wake": 500, "number": 1}),
        ];
        let frames: Vec<u8> = messages
            .iter()
            .flat_map(|message| text_frame(&message.to_string()))
            .collect();
        // Half of them come in, and then say something damaged.
        let mut greeting = app.greeting().into_bytes();
        if case % 2 == 0 {
            greeting = damage(greeting, &mut random);
            let _ = stream.write_all(&greeting);
        } else {
            stream.write_all(&greeting).unwrap();
            assert!(read_head(&mut stream).contains("101"));
            let _ = stream.write_all(&damage(frames, &mut random));
        }
        let _ = stream.shutdown(std::net::Shutdown::Write);
        read_bytes(&mut stream);
    }
    let all: Vec<_> = app.joined.try_iter().collect();
    assert!(all.len() >= 40);
    wait(|| all.iter().all(Script::is_gone));
    app.join();
}

#[test]
fn the_two_examples_are_short_and_speak_to_this_server() {
    for example in [
        include_str!("../../../plugins/outside/lines.mjs"),
        include_str!("../../../plugins/outside/live.html"),
    ] {
        assert!(example.lines().count() < 60);
        let connects = format!(
            "new WebSocket(\"ws://127.0.0.1:{}\", [\"qaraoke.v1\", ",
            Programs::PORT
        );
        assert!(example.contains(&connects));
    }
}
