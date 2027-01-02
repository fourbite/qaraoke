//! Programs on this computer, with a real server and real connections.

use std::{
    io::{Read, Write},
    net::{Shutdown, TcpListener, TcpStream},
    sync::mpsc::{self, Receiver},
    thread,
};

use serde_json::{Value, json};

use super::{plugins_page::again, *};
use crate::programs::{Programs, ProgramsNow};

/// A program that is in, and all that it has heard.
struct Program {
    stream: TcpStream,
    news: Receiver<Value>,
    heard: Vec<Value>,
}

/// The first line of the answer to this code. Nobody waits for the app.
fn greet(address: &str, code: &str) -> (TcpStream, String) {
    let host = address.strip_prefix("ws://").unwrap();
    let mut stream = TcpStream::connect(host).unwrap();
    stream.set_read_timeout(Some(ms(20_000))).unwrap();
    let greeting = format!(
        "GET / HTTP/1.1\r\nHost: {host}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n\
         Sec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
         Sec-WebSocket-Protocol: qaraoke.v1, {code}\r\n\r\n"
    );
    stream.write_all(greeting.as_bytes()).unwrap();
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut byte = [0];
        stream.read_exact(&mut byte).unwrap();
        head.extend(byte);
    }
    let head = String::from_utf8(head).unwrap();
    (stream, head.lines().next().unwrap().to_owned())
}

/// The next message, and nothing when the connection has ended.
fn read_message(stream: &mut TcpStream) -> Option<Value> {
    let mut head = [0; 2];
    stream.read_exact(&mut head).ok()?;
    let mut length = usize::from(head[1]);
    if length == 126 {
        let mut long = [0; 2];
        stream.read_exact(&mut long).ok()?;
        length = u16::from_be_bytes(long).into();
    }
    let mut content = vec![0; length];
    stream.read_exact(&mut content).ok()?;
    serde_json::from_slice(&content).ok()
}

impl Program {
    fn say(&mut self, what: &Value) {
        let text = what.to_string();
        let length = u8::try_from(text.len()).unwrap();
        assert!(length < 126);
        // With a mask that changes nothing.
        let head = [0x81, 0x80 | length, 0, 0, 0, 0];
        self.stream
            .write_all(&[&head, text.as_bytes()].concat())
            .unwrap();
    }

    fn act(&mut self, act: &Value) {
        self.say(&json!({ "do": [act] }));
    }

    fn listen(&mut self) {
        self.heard.extend(self.news.try_iter());
    }

    /// The last thing of this kind.
    fn last(&mut self, what: &str) -> Option<Value> {
        self.listen();
        let mut heard = self.heard.iter().rev();
        heard.find(|event| event["what"] == what).cloned()
    }

    fn forget(&mut self) {
        self.listen();
        self.heard.clear();
    }

    /// Nothing more comes, because the connection has ended.
    fn is_out(&mut self) -> bool {
        self.listen();
        self.news.try_recv() == Err(mpsc::TryRecvError::Disconnected)
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        // The thread that reads has the connection too.
        let _ = self.stream.shutdown(Shutdown::Both);
    }
}

impl Party {
    fn programs<T>(&mut self, read: impl FnOnce(&Programs, &App) -> T) -> T {
        let window = self.window.clone();
        self.cx
            .read(|cx| read(window.read(cx).programs.read(cx), cx))
    }

    fn programs_now(&mut self) -> ProgramsNow {
        self.programs(Programs::now)
    }

    fn way_in(&mut self) -> Option<(String, String)> {
        self.programs(|programs, cx| Some((programs.address()?, programs.code(cx)?.to_string())))
    }

    /// Goes to this many rows below the switch for programs, and opens the settings for it.
    fn select_programs(&mut self, below: usize) {
        if self.settings().is_none() {
            self.press(&command(","));
        }
        let page = self.settings().unwrap();
        let ends = self.cx.read(|cx| page.read(cx).ends_of_rows(cx));
        let is_switch =
            |heading: &str| [words::PROGRAMS.thai, words::PROGRAMS.english].contains(&heading);
        let place = ends.iter().position(|row| is_switch(&row[0])).unwrap();
        (0..50).for_each(|_| self.press("up"));
        (0..place + below).for_each(|_| self.press("down"));
    }

    /// What the selected row says, and what is at its end.
    fn selected_row(&mut self) -> Option<(String, String)> {
        let page = self.settings()?;
        let text = self.selected_setting()?;
        let ends = self.cx.read(|cx| page.read(cx).selected_end(cx))?;
        Some((text, ends))
    }

    fn about_row(&mut self) -> Option<String> {
        let page = self.settings()?;
        self.cx.read(|cx| page.read(cx).about_selected(cx))
    }

    /// Turns them on in the settings and leaves those.
    fn let_programs_in(&mut self) {
        self.select_programs(0);
        self.press("enter enter");
        self.wait_until(|party| party.way_in().is_some());
        self.press("escape");
    }

    /// A program with the code of the app.
    fn join(&mut self) -> Program {
        let (address, code) = self.way_in().unwrap();
        let (stream, answer) = greet(&address, &code);
        assert_eq!(answer, "HTTP/1.1 101 Switching Protocols");
        let (sender, news) = mpsc::channel();
        let mut from = stream.try_clone().unwrap();
        // A song may take longer than that.
        from.set_read_timeout(None).unwrap();
        thread::spawn(move || {
            while let Some(message) = read_message(&mut from) {
                let _ = sender.send(message);
            }
        });
        let mut program = Program {
            stream,
            news,
            heard: Vec::new(),
        };
        // The queue is always among the first things.
        self.hears(&mut program, "queue");
        program
    }

    /// Waits until it has heard something of this kind, and gives that.
    #[track_caller]
    fn hears(&mut self, program: &mut Program, what: &str) -> Value {
        self.settle_until(|_| program.last(what).is_some());
        program.last(what).unwrap()
    }

    /// Programs work in real time, and the clock of the test stands still meanwhile.
    #[track_caller]
    fn settle_until(&mut self, mut is_done: impl FnMut(&mut Self) -> bool) {
        let start = Instant::now();
        loop {
            self.cx.run_until_parked_with_frame();
            if is_done(self) {
                return;
            }
            WAITING.check(start.elapsed());
            thread::sleep(ms(1));
        }
    }

    fn told_why(&mut self, program: &mut Program) -> Value {
        let why = self.hears(program, "refused")["why"].clone();
        program.forget();
        why
    }
}

fn three_songs() -> Folder {
    let folder = two_songs();
    folder.add_song_with("Stars", "Nok", 60_000, &["la la", "na na"]);
    folder
}

#[test]
fn programs_are_off_until_somebody_has_read_what_they_can_do() {
    let mut party = Party::new(two_songs());
    party.select_programs(0);
    assert_eq!(party.selected_setting().as_deref(), Some("ปิด"));
    party.press("enter");
    let question = Some(words::PROGRAMS_QUESTION.thai);
    assert_eq!(party.selected_setting().as_deref(), question);
    // Another row means no.
    party.press("up down");
    assert_eq!(party.selected_setting().as_deref(), Some("ปิด"));
    assert_eq!(
        (party.programs_now(), party.way_in()),
        (ProgramsNow::Off, None)
    );

    party.press("enter enter");
    party.wait_until(|party| party.way_in().is_some());
    let none = Some("เปิด ยังไม่มีโปรแกรม");
    assert_eq!(party.selected_setting().as_deref(), none);
    let (address, code) = party.way_in().unwrap();
    assert!(address.starts_with("ws://127.0.0.1:"));
    let program = party.join();
    party.wait_until(|party| party.programs_now() == ProgramsNow::On(1));
    assert_eq!(party.selected_setting().as_deref(), Some("เปิด มี 1 โปรแกรม"));
    drop(program);
    party.wait_until(|party| party.programs_now() == ProgramsNow::On(0));

    // The row below has the address, and Enter copies the code, which nobody has to see.
    party.press("down");
    let row = |says: words::Text| Some((address.clone(), says.thai.to_owned()));
    assert_eq!(party.selected_row(), row(words::COPY_CODE));
    assert_eq!(
        party.about_row().as_deref(),
        Some(words::CODE_IS_A_KEY.thai)
    );
    party.press("enter");
    let copied = party
        .cx
        .update(|_, cx| cx.read_clipboard(gpui::ClipboardKind::Standard));
    assert_eq!(copied.unwrap().text(), Some(code));
    assert_eq!(party.selected_row(), row(words::COPIED));

    // Off again with one Enter, and on again without the question.
    party.press("up enter");
    assert_eq!(
        (party.programs_now(), party.way_in()),
        (ProgramsNow::Off, None)
    );
    party.wait_until(|_| TcpStream::connect(address.strip_prefix("ws://").unwrap()).is_err());
    party.press("enter");
    party.wait_until(|party| party.way_in().is_some());
}

#[test]
fn a_program_hears_the_song_with_its_lines_and_beats() {
    let mut party = Party::new(three_songs());
    party.let_programs_in();
    let mut first = party.join();
    party.sing("Stars");
    let start = party.hears(&mut first, "start");
    for (name, value) in [
        ("title", json!("Stars")),
        ("artist", json!("Nok")),
        ("settings", json!({})),
        ("remembered", json!(null)),
        ("number", json!(0)),
    ] {
        assert_eq!(start[name], value, "{name}");
    }
    party.play(ms(600));
    let line = party.hears(&mut first, "line");
    assert_eq!((&line["line"], &line["text"]), (&json!(0), &json!("la la")));
    let beat = party.hears(&mut first, "beat");
    assert_eq!(beat["every"], 500);
    // Nothing of it is on the stage.
    let scripts = party.scripts();
    let of_scripts = party
        .cx
        .read(|cx| (scripts.read(cx).are_on(), scripts.read(cx).are_seen()));
    assert_eq!(of_scripts, (false, false));

    // One that comes in the middle hears where the song is.
    let mut second = party.join();
    assert_eq!(party.hears(&mut second, "start")["title"], "Stars");
    assert_eq!(party.hears(&mut second, "line")["text"], "la la");
    party.press("space");
    for program in [&mut first, &mut second] {
        party.hears(program, "pause");
    }
}

#[test]
fn a_program_acts_like_a_script() {
    let mut party = Party::new(three_songs());
    party.let_programs_in();
    party.sing("Stars");
    party.leave_alone(ms(5000));
    let (mut program, mut other) = (party.join(), party.join());
    program.act(&json!({"search": "Moon"}));
    let found = party.hears(&mut program, "found");
    assert_eq!(found["songs"][0]["title"], "Moon");
    let moon = found["songs"][0]["song"].clone();
    let _ = program.last("queue");
    program.forget();
    program.act(&json!({ "add": moon }));
    let queue = party.hears(&mut program, "queue");
    assert_eq!(
        (&queue["count"], &queue["songs"][0]["own"]),
        (&json!(1), &json!(true))
    );
    assert_eq!(party.queue(), ["Moon"]);
    assert!(other.last("found").is_none());

    program.act(&json!({"key": 2}));
    assert_eq!(party.hears(&mut program, "tune")["key"], 2);
    program.act(&json!({"say": "ทีมส้มนำ"}));
    party.wait_until(|party| party.value_there().as_deref() == Some("โปรแกรม: ทีมส้มนำ"));
    // It can ask for a key and for a time.
    program.say(&json!({"keys": ["F3"], "wake": 300}));
    party.settle_until(|party| {
        party.cx.advance_clock(ms(100));
        program.last("wake").is_some()
    });
    party.press("f3");
    assert_eq!(party.hears(&mut program, "key")["key"], "F3");
    assert!(other.last("key").is_none());

    // A person wins.
    party.press("space");
    program.act(&json!({"next": true}));
    assert_eq!(party.told_why(&mut program), "person");
    // What does not work is said to the one that asked.
    party.leave_alone(ms(5000));
    program.act(&json!({"remove": 99}));
    assert_eq!(party.told_why(&mut program), "gone");
    assert!(other.last("refused").is_none());
}

#[test]
fn all_programs_together_have_the_limits_of_one_script() {
    let mut party = Party::new(three_songs());
    party.let_programs_in();
    party.sing("Stars");
    party.leave_alone(ms(5000));
    let mut first = party.join();
    first.act(&json!({"search": "Moon"}));
    let moon = party.hears(&mut first, "found")["songs"][0]["song"].clone();
    for _ in 0..3 {
        first.act(&json!({ "add": moon }));
    }
    party.wait_until(|party| party.queue().len() == 3);
    // Coming back gives nothing new, and its songs are still its own.
    drop(first);
    let mut again = party.join();
    assert_eq!(again.last("queue").unwrap()["songs"][0]["own"], true);
    again.act(&json!({ "add": moon }));
    assert_eq!(party.told_why(&mut again), "full");
    // That were five things.
    let mut other = party.join();
    for _ in 0..8 {
        again.act(&json!({"remove": 99}));
        other.act(&json!({"remove": 99}));
    }
    let mut all = |why: &str| {
        let both = [&mut again, &mut other].map(|program| {
            program.listen();
            program.heard.iter().filter(|it| it["why"] == why).count()
        });
        both[0] + both[1]
    };
    party.settle_until(|_| all("many") > 0);
    // One after the other, so that nothing of it is on its way.
    assert_eq!((all("gone"), all("many")), (15, 1));
}

#[test]
fn a_new_code_sends_every_program_away() {
    let mut party = Party::new(two_songs());
    party.let_programs_in();
    let (address, old) = party.way_in().unwrap();
    let mut programs = [party.join(), party.join()];
    // One that has come in, and the app does not know of it yet.
    let (mut late, answer) = greet(&address, &old);
    assert!(answer.contains("101"));
    party.select_programs(2);
    let row = Some(words::CHANGE_PROGRAM_CODE.thai);
    assert_eq!(party.selected_setting().as_deref(), row);
    party.press("enter");
    let question = [words::NEW_CODE_QUESTION, words::USE_NEW_CODE];
    let question = question.map(|text| text.thai.to_owned());
    assert_eq!(party.selected_row(), Some(question.into()));
    assert_eq!(party.way_in(), Some((address.clone(), old.clone())));
    party.press("enter");
    let row = Some(words::CODE_IS_NEW.thai);
    assert_eq!(party.selected_setting().as_deref(), row);
    assert_eq!(party.programs_now(), ProgramsNow::On(0));
    party.settle_until(|_| programs.iter_mut().all(Program::is_out));
    while read_message(&mut late).is_some() {}

    let (same, new) = party.way_in().unwrap();
    assert!(same == address && new != old);
    assert_eq!(greet(&address, &old).1, "HTTP/1.1 404 Not Found");
    party.join();
}

#[test]
fn the_switch_and_the_code_are_there_at_the_next_start() {
    let mut party = Party::new(two_songs());
    party.let_programs_in();
    let (_, code) = party.way_in().unwrap();
    let kept = party.on_host(|host, _| host.setting("programs_code").map(str::to_owned));
    assert_eq!(kept.as_deref(), Some(&*code));
    for name in ["programs", "programs_code"] {
        assert!(!crate::host::goes_along(name));
    }
    let mut party = again(party, Arc::default());
    party.wait_until(|party| party.way_in().is_some());
    assert_eq!(party.way_in().unwrap().1, code);
}

#[test]
fn the_key_for_all_plugins_turns_programs_off_too() {
    let mut party = Party::new(two_songs());
    party.let_programs_in();
    let code = party.way_in().unwrap().1;
    let mut program = party.join();
    // Although no plugin was ever added.
    let key = command("shift-x");
    party.press(&key);
    party.settle_until(|_| program.is_out());
    party.select_programs(0);
    let row = ["ปิดไว้พร้อมปลั๊กอินทั้งหมด", words::PLUGINS_KEY];
    assert_eq!(party.selected_row(), Some(row.map(str::to_owned).into()));
    assert_eq!(party.way_in(), None);
    party.press(&key);
    party.wait_until(|party| party.way_in().is_some());
    assert_eq!(party.way_in().unwrap().1, code);
}

#[test]
fn a_port_that_is_taken_is_said_and_can_be_tried_again() {
    let taken = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let room = Arc::new(Mutex::new(Room::default()));
    room.lock().unwrap().program_port = taken.local_addr().unwrap().port();
    let folder = two_songs();
    let sound_font = folder.sound_font();
    let mut party = Party::start(folder, Some(sound_font), room);
    party.select_programs(0);
    party.press("enter enter");
    party.wait_until(|party| party.programs_now() == ProgramsNow::Refused);
    assert_eq!(party.selected_setting().as_deref(), Some("เปิดไม่ได้"));
    let trouble = |party: &mut Party| {
        let page = party.settings().unwrap();
        party.cx.read(|cx| page.read(cx).trouble_text(cx))
    };
    assert_eq!(
        trouble(&mut party).as_deref(),
        Some(words::NO_PROGRAMS.thai)
    );
    drop(taken);
    party.press("enter");
    assert_eq!(
        (party.programs_now(), trouble(&mut party)),
        (ProgramsNow::Off, None)
    );
    party.press("enter");
    party.wait_until(|party| party.way_in().is_some());
}

/// Nobody can take a name back from a program, but it hears that the name is gone.
#[test]
fn a_program_hears_when_a_name_is_deleted() {
    let mut party = Party::new(three_songs());
    party.let_programs_in();
    party.sing("Stars");
    let scripts = party.scripts();
    let song = |singer: &str| crate::scripts::Song {
        title: "Stars".to_owned(),
        singer: singer.to_owned(),
        ..Default::default()
    };
    party.cx.update(|_, cx| {
        scripts.update(cx, |it, cx| {
            it.begin_song(song("Nok"), Default::default(), cx)
        });
    });
    let mut program = party.join();
    assert_eq!(party.hears(&mut program, "start")["singer"], "Nok");
    let number = program.last("start").unwrap()["number"].clone();
    program.forget();
    party.cx.update(|_, cx| {
        scripts.update(cx, |it, cx| {
            it.forget_singer();
            it.forget_name("Nok", cx);
        });
    });
    let start = party.hears(&mut program, "start");
    assert_eq!((&start["singer"], &start["number"]), (&json!(""), &number));
}
