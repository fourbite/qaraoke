//! The server as phones and the app see it, with real connections on this computer.

use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver},
    },
    time::{Duration, Instant},
};

use serde_json::Value;

use crate::{
    Ask, Message, Panel, Remote, Sent, StartError, ask::lock, home::Home, server::listen,
    test_party::TestParty,
};

/// Longer than any test should take, so that a broken server fails a test and does not stop it.
const LONG: Duration = Duration::from_secs(8);

type SharedParty = Arc<Mutex<TestParty>>;

/// A server whose app answers at once.
pub(crate) fn open(songs: usize) -> (Remote, SharedParty) {
    let party = Arc::new(Mutex::new(TestParty::new(songs)));
    let remote = Remote::start_alone({
        let party = party.clone();
        move |ask| lock(&party).answer(ask)
    });
    (remote.unwrap(), party)
}

/// A server whose app answers when the test does.
fn open_unanswered() -> (Remote, Receiver<Ask>) {
    let (sender, asks) = mpsc::channel();
    let remote = Remote::start_alone(move |ask| _ = sender.send(ask)).unwrap();
    (remote, asks)
}

fn open_with(home: Home, patience: Duration) -> Remote {
    let listener = listen(Ipv4Addr::LOCALHOST, 0).unwrap();
    Remote::start_on(listener, home, patience, drop).unwrap()
}

/// The host and the code of a server.
pub(crate) fn parts(remote: &Remote) -> (String, String) {
    let address = remote.address();
    let (host, code) = address
        .strip_prefix("http://")
        .and_then(|rest| rest.strip_suffix('/'))
        .and_then(|rest| rest.split_once('/'))
        .unwrap();
    (host.to_owned(), code.to_owned())
}

pub(crate) fn connect(host: &str) -> TcpStream {
    let stream = TcpStream::connect(host).unwrap();
    stream.set_read_timeout(Some(LONG)).unwrap();
    stream
}

/// Everything the server says to these bytes. Empty when it only closes the connection.
fn send(host: &str, bytes: &[u8]) -> String {
    String::from_utf8(send_for_bytes(host, bytes)).unwrap()
}

fn send_for_bytes(host: &str, bytes: &[u8]) -> Vec<u8> {
    let mut stream = connect(host);
    let _ = stream.write_all(bytes);
    read_bytes(&mut stream)
}

pub(crate) fn read(stream: &mut TcpStream) -> String {
    String::from_utf8(read_bytes(stream)).unwrap()
}

pub(crate) fn read_bytes(stream: &mut TcpStream) -> Vec<u8> {
    let mut answer = Vec::new();
    // A connection that is cut off is fine here, but not one that stays.
    let end = stream.read_to_end(&mut answer);
    let is_stuck = |error: std::io::Error| {
        use std::io::ErrorKind::{TimedOut, WouldBlock};
        matches!(error.kind(), TimedOut | WouldBlock)
    };
    assert!(!end.is_err_and(is_stuck), "the connection stays open");
    answer
}

fn request(host: &str, line: &str, key: u8, body: &str) -> String {
    let length = body.len();
    format!(
        "{line} HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\nQaraoke-Phone: {key:032x}\r\n\
         Content-Length: {length}\r\n\r\n{body}"
    )
}

/// What the page on a phone gets: the status and the body.
pub(crate) fn ask(remote: &Remote, key: u8, line: &str, body: &str) -> (String, Value) {
    let (host, code) = parts(remote);
    let line = line.replacen(' ', &format!(" /{code}/api/"), 1);
    let answer = send(&host, request(&host, &line, key, body).as_bytes());
    let (head, body) = answer.split_once("\r\n\r\n").unwrap();
    let status = head.split(' ').nth(1).unwrap();
    (status.to_owned(), serde_json::from_str(body).unwrap())
}

#[test]
fn a_guest_finds_adds_and_takes_back_a_song() {
    let (remote, party) = open(3);
    assert_eq!(remote.phones(), 0);
    let (status, songs) = ask(&remote, 1, "GET songs?search=Song+2", "");
    assert_eq!(
        (&*status, &songs["songs"][0]["title"]),
        ("200", &"Song 2".into())
    );
    let body = format!(
        r#"{{"song": {}, "singer": "พี่เอ"}}"#,
        songs["songs"][0]["song"]
    );
    let (status, queue) = ask(&remote, 1, "POST queue", &body);
    assert_eq!(
        (&*status, &queue["waiting"][0]["singer"]),
        ("200", &"พี่เอ".into())
    );
    assert_eq!(lock(&party).titles(), ["Song 2"]);

    let (_, theirs) = ask(&remote, 2, "GET queue", "");
    assert_eq!(theirs["waiting"][0]["mine"], false);
    let (status, _) = ask(&remote, 2, "DELETE queue/0", "");
    assert_eq!(status, "404");
    let (status, queue) = ask(&remote, 1, "DELETE queue/0", "");
    assert_eq!(
        (&*status, queue["waiting"].to_string()),
        ("200", "[]".to_owned())
    );
    assert!(lock(&party).titles().is_empty());
    // Both keys come from the same address.
    assert_eq!(remote.phones(), 1);
}

#[test]
fn a_guest_hears_why_not() {
    let (remote, _party) = open(1);
    let (_, songs) = ask(&remote, 1, "GET songs", "");
    assert_eq!(songs["songs"][0]["song"], 0);
    let body = r#"{"song": 0, "singer": "Aek"}"#;
    let refused = |answer: (String, Value)| (answer.0, answer.1["error"].clone());
    let expected = |status: &str, reason: &str| (status.to_owned(), reason.into());
    let broken = refused(ask(&remote, 1, "POST queue", "{"));
    assert_eq!(broken, expected("400", "broken"));
    let unknown = refused(ask(&remote, 1, "GET settings", ""));
    assert_eq!(unknown, expected("404", "not found"));
    for _ in 0..3 {
        assert_eq!(ask(&remote, 1, "POST queue", body).0, "200");
    }
    // That was 4 + 1 + 1 + 3 * 10 of the 40.
    let often = refused(ask(&remote, 1, "POST queue", body));
    assert_eq!(often, expected("429", "often"));
}

#[test]
fn a_guest_sends_a_message_and_hears_when_the_next_one_can_go() {
    let (remote, party) = open(0);
    let body = r#"{"to": 4, "name": "พี่เอ", "text": "สุขสันต์วันเกิด"}"#;
    let (status, answer) = ask(&remote, 1, "POST messages", body);
    assert_eq!((&*status, &answer["error"]), ("404", &"not found".into()));
    lock(&party).panels = vec![Panel {
        id: 4,
        write: true,
        ..Panel::default()
    }];
    let (_, queue) = ask(&remote, 1, "GET queue", "");
    assert_eq!(queue["panels"][0]["id"], 4);
    let (status, answer) = ask(&remote, 1, "POST messages", body);
    assert_eq!((&*status, answer.to_string()), ("200", "{}".to_owned()));
    let expected = Message {
        to: 4,
        name: "พี่เอ".to_owned(),
        what: Sent::Text("สุขสันต์วันเกิด".to_owned()),
    };
    assert_eq!(lock(&party).told, [expected]);
    let (status, answer) = ask(&remote, 1, "POST messages", body);
    assert_eq!((&*status, &answer["error"]), ("429", &"wait".into()));
    assert!((1..=5).contains(&answer["seconds"].as_u64().unwrap()));
}

#[test]
fn everybody_else_gets_the_same_answer() {
    let (remote, party) = open(1);
    let (host, code) = parts(&remote);
    let good = request(&host, &format!("GET /{code}/api/queue"), 1, "");
    assert!(send(&host, good.as_bytes()).starts_with("HTTP/1.1 200 OK\r\n"));

    let nothing = send(&host, b"nonsense\r\n\r\n");
    assert!(nothing.starts_with("HTTP/1.1 404 Not Found\r\n"));
    let other_code = parts(&open(0).0).1;
    let last = code.len() - 1;
    for bad in [
        good.replace(&code, &other_code),
        good.replace(&code, &code[..last]),
        good.replace(&code, &format!("{code}a")),
        good.replace(&code, ""),
        good.replace(&format!("/{code}/api/queue"), "/"),
        good.replace("Host: ", "Host: www."),
        good.replace("Origin: http://", "Origin: http://www."),
        good.replace("Content-Length: 0", "Sec-Fetch-Site: cross-site"),
        good.replace("Content-Length: 0", "Content-Length: 1025"),
    ] {
        assert_eq!(send(&host, bad.as_bytes()), nothing, "{bad}");
    }
    assert!(lock(&party).titles().is_empty());
}

/// A tap on a link in a chat, where the browser knows nothing of the page yet.
#[test]
fn the_page_opens_from_a_chat_and_uses_up_nothing() {
    let (remote, asks) = open_unanswered();
    let (host, code) = parts(&remote);
    let tap = |target: &str| {
        let line = format!("GET {target} HTTP/1.1\r\nHost: {host}\r\nSec-Fetch-Site: cross-site");
        send_for_bytes(&host, format!("{line}\r\n\r\n").as_bytes())
    };
    // More often than a phone may ask for the queue.
    for _ in 0..50 {
        let answer = tap(&format!("/{code}/"));
        let end = answer.windows(4).position(|it| it == b"\r\n\r\n").unwrap();
        let head = str::from_utf8(&answer[..end]).unwrap();
        assert!(head.starts_with("HTTP/1.1 200 OK\r\n"), "{head}");
        assert_eq!(&answer[end + 4..], include_bytes!("page.html.gz"));
    }
    assert_eq!(remote.phones(), 0);
    let nothing = send(&host, b"nonsense\r\n\r\n");
    for target in ["/", "/abcdefgh/", &*format!("/{code}/api/queue")] {
        assert_eq!(tap(target), nothing.as_bytes(), "{target}");
    }
    // The app was never asked.
    assert!(asks.try_recv().is_err());
}

#[test]
fn guessing_the_code_does_not_disturb_the_guests() {
    let (remote, _party) = open(1);
    let (host, _) = parts(&remote);
    for _ in 0..100 {
        let guess = request(&host, "GET /abcdefgh/api/queue", 1, "");
        assert!(send(&host, guess.as_bytes()).contains("404 Not Found"));
    }
    assert_eq!(remote.phones(), 0);
    assert_eq!(ask(&remote, 1, "GET queue", "").0, "200");
}

#[test]
fn nobody_from_outside_gets_a_byte() {
    // To a server in another network, this computer is outside.
    let home = Home::new(
        Ipv4Addr::new(192, 168, 1, 5),
        Ipv4Addr::new(255, 255, 255, 0),
    );
    let remote = open_with(home, LONG);
    let address = parts(&remote).0.parse::<SocketAddr>().unwrap();
    let host = format!("127.0.0.1:{}", address.port());
    assert_eq!(send(&host, b"GET / HTTP/1.1\r\n\r\n"), "");
}

#[test]
fn nothing_is_open_after_it_is_turned_off() {
    let (remote, asks) = open_unanswered();
    let (host, code) = parts(&remote);
    let mut party = TestParty::new(1);

    let mut search = connect(&host);
    let line = format!("GET /{code}/api/songs");
    search
        .write_all(request(&host, &line, 1, "").as_bytes())
        .unwrap();
    party.answer(asks.recv_timeout(LONG).unwrap());
    assert!(read(&mut search).contains("Song 0"));

    let mut waiting = connect(&host);
    let add = request(
        &host,
        &format!("POST /{code}/api/queue"),
        1,
        r#"{"song": 0, "singer": "A"}"#,
    );
    waiting.write_all(add.as_bytes()).unwrap();
    let ask = asks.recv_timeout(LONG).unwrap();
    // This does not wait for the app, which has not answered yet and is what turns it off.
    let start = Instant::now();
    drop(remote);
    assert!(start.elapsed() < Duration::from_secs(2));
    assert!(TcpStream::connect(&host).is_err());
    party.answer(ask);
    assert!(party.titles().is_empty());
    assert!(read(&mut waiting).contains("busy"));
}

#[test]
fn a_new_code_sends_everybody_away_at_once() {
    let (remote, asks) = open_unanswered();
    let (host, code) = parts(&remote);
    let mut party = TestParty::new(1);
    party.add_at_computer("Song 0");
    let mut waiting = connect(&host);
    let look = request(&host, &format!("GET /{code}/api/queue"), 1, "");
    waiting.write_all(look.as_bytes()).unwrap();
    let late = asks.recv_timeout(LONG).unwrap();
    assert_eq!(remote.phones(), 1);

    remote.change_code().unwrap();
    assert_eq!(remote.phones(), 0);
    party.answer(late);
    assert!(read(&mut waiting).contains("busy"));
    // The port is the same, so a phone still knows the name of its guest there.
    let (same_host, new_code) = parts(&remote);
    assert_eq!(same_host, host);
    assert_ne!(new_code, code);
    assert!(send(&host, look.as_bytes()).contains("404 Not Found"));
    let page = send_for_bytes(
        &host,
        look.replace(&code, &new_code)
            .replace("/api/queue", "/")
            .as_bytes(),
    );
    assert!(page.starts_with(b"HTTP/1.1 200 OK"));
}

#[test]
fn nothing_is_granted_after_it_is_closed_and_before_it_is_gone() {
    let (remote, asks) = open_unanswered();
    let (host, code) = parts(&remote);
    let mut waiting = connect(&host);
    let look = request(&host, &format!("GET /{code}/api/queue"), 1, "");
    waiting.write_all(look.as_bytes()).unwrap();
    let late = asks.recv_timeout(LONG).unwrap();
    remote.close();
    TestParty::new(1).answer(late);
    assert!(read(&mut waiting).contains("busy"));
    drop(remote);
    assert!(TcpStream::connect(&host).is_err());
}

/// A search can take longer than a frame of the lyrics, so it must not hold up what the app answers next to it.
#[test]
fn the_queue_is_answered_while_a_search_goes_on() {
    let (remote, asks) = open_unanswered();
    let (host, code) = parts(&remote);
    let begin = |line: &str| {
        let mut stream = connect(&host);
        let request = request(&host, &format!("GET /{code}/api/{line}"), 1, "");
        stream.write_all(request.as_bytes()).unwrap();
        (stream, asks.recv_timeout(LONG).unwrap())
    };
    let (mut searching, search) = begin("songs?search=Song");
    let (mut looking, queue) = begin("queue");
    let (Ask::Search(search), Ask::Party(queue)) = (search, queue) else {
        panic!("these are a search and a look at the queue");
    };
    let mut party = TestParty::new(3);
    let songs = party.search("");
    let (done, is_done) = mpsc::channel();
    let thread = std::thread::spawn(move || {
        search.answer(|text, most| {
            assert_eq!((text, most), ("Song", 50));
            is_done.recv_timeout(LONG).unwrap();
            songs
        });
    });
    queue.answer(&mut party);
    assert!(read(&mut looking).contains("waiting"));
    done.send(()).unwrap();
    thread.join().unwrap();
    assert!(read(&mut searching).contains("Song 2"));
}

#[test]
fn it_knows_its_network() {
    let (remote, _party) = open(0);
    assert_eq!(remote.home(), Home::ALONE);
}

#[test]
fn an_app_without_time_says_so() {
    let party = open_with(Home::ALONE, LONG);
    let (status, answer) = ask(&party, 1, "GET queue", "");
    assert_eq!((&*status, &answer["error"]), ("503", &"busy".into()));
}

#[test]
fn a_song_is_not_added_for_a_phone_that_stopped_waiting() {
    use crate::{
        guests::Guests,
        http::Request,
        wish::{Key, PartyWish, Wish},
    };

    let mut party = TestParty::new(1);
    let headers = [("qaraoke-phone", "00000000000000000000000000000001")];
    let request = Request::made("GET", "", &headers, br#"{"song": 0, "singer": "A"}"#);
    let guest = crate::guests::Guest {
        key: Key::read(&request).unwrap(),
        address: Ipv4Addr::LOCALHOST,
    };
    let open = Arc::new(Mutex::new(Some(Guests::default())));
    let (nobody, answer) = Ask::new(Wish::Search(String::new()), guest, open.clone());
    drop(answer);
    let Ask::Search(nobody) = nobody else {
        panic!("this is a search");
    };
    nobody.answer(|_, _| panic!("nobody waits for these songs"));
    let (search, _answer) = Ask::new(Wish::Search(String::new()), guest, open.clone());
    party.answer(search);
    let add = || {
        Wish::Party(PartyWish::Add {
            song: 0,
            singer: "A".to_owned(),
        })
    };
    let (late, answer) = Ask::new(add(), guest, open.clone());
    drop(answer);
    party.answer(late);
    assert!(party.titles().is_empty());
    let (again, _answer) = Ask::new(add(), guest, open);
    party.answer(again);
    assert_eq!(party.titles(), ["Song 0"]);
}

#[test]
fn each_start_has_a_new_code() {
    let codes = [open(0).0, open(0).0].map(|remote| parts(&remote).1);
    assert_ne!(codes[0], codes[1]);
}

#[test]
fn a_slow_phone_is_cut_off() {
    let remote = open_with(Home::ALONE, Duration::from_millis(200));
    let (host, _) = parts(&remote);
    let mut stream = connect(&host);
    let start = Instant::now();
    // Each byte comes in time, but not the whole request.
    while start.elapsed() < LONG && stream.write_all(b"G").is_ok() {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(start.elapsed() < LONG / 2, "{:?}", start.elapsed());
}

#[test]
fn too_many_connections_are_closed_at_once() {
    let (remote, _party) = open(0);
    let (host, _) = parts(&remote);
    let mut quiet: Vec<_> = (0..8).map(|_| connect(&host)).collect();
    // They are taken in the order in which they came.
    assert_eq!(read(&mut connect(&host)), "");
    // One that ends makes room.
    let mut first = quiet.remove(0);
    first.write_all(b"nonsense\r\n\r\n").unwrap();
    assert!(read(&mut first).contains("404"));
    drop(first);
    let start = Instant::now();
    while !send(&host, b"nonsense\r\n\r\n").contains("404") {
        assert!(start.elapsed() < LONG);
    }
}

#[test]
fn a_port_that_is_taken_is_no_problem() {
    let first = listen(Ipv4Addr::LOCALHOST, 0).unwrap();
    let port = first.local_addr().unwrap().port();
    let second = listen(Ipv4Addr::LOCALHOST, port).unwrap();
    assert_ne!(second.local_addr().unwrap().port(), port);
    drop(first);
    let third = listen(Ipv4Addr::LOCALHOST, port).unwrap();
    assert_eq!(third.local_addr().unwrap().port(), port);
}

#[test]
fn an_error_says_what_is_wrong() {
    let none = StartError::NoHomeNetwork.to_string();
    assert_eq!(none, "this computer is in no home network");
    let unknown = StartError::UnknownNetwork.to_string();
    assert_eq!(unknown, "no network is known to be the one at home");
    let system = StartError::from(std::io::Error::other("no room"));
    assert_eq!(system.to_string(), "no room");
}
