//! Scripts that load from the network, from the question to the answer. What stops a request is in `network/tests.rs`.

use std::sync::mpsc::{Receiver, Sender, channel};

use qaraoke_plugins::{Use, hash_of};
use serde_json::{Value, json};

use super::{script_plugins::only_script, *};
use crate::network::tests::{API, LAMP, Server, Stream, World, ok};

/// Loads with `F1`, and says what it heard, without the start, the queue and the beats.
fn loads(address: &str, count: usize) -> String {
    format!(
        "const heard = [];
         function hear(event) {{
             const text = {{key: event.key, line: 'line', loaded: event.status + event.text, refused: event.load === '{address}' ? event.why : '?'}}[event.what];
             if (text) heard.push(text);
             const answer = {{keys: ['F1', 'F2'], parts: [{{name: 'a', shapes: [{{text: heard.slice(-6).join(' '), at: [0, 0]}}]}}]}};
             if (event.key === 'F1') answer.do = Array({count}).fill({{load: '{address}'}});
             return answer;
         }}"
    )
}

const PLACE: &str = "https://api.example.com/";

fn uses() -> Value {
    json!({"uses": {"network": ["api.example.com"], "home": true}})
}

/// A server that answers one request each time it is told to, and the one who tells it.
fn holds() -> (Server, Sender<()>) {
    let (go, wait): (Sender<()>, Receiver<()>) = channel();
    let talk = move |stream: &mut dyn Stream, _: &str| {
        let _ = wait.recv();
        let _ = stream.write_all(ok("sun").as_bytes());
        let _ = stream.flush();
    };
    (Server::talks(true, Box::new(talk)), go)
}

impl Party {
    /// With this package on, a song, and a network that has only this server.
    fn on_network(file: &[u8], server: &Server) -> Self {
        let mut party = Self::with_plugins(&[file.to_vec()]);
        let world = World::default()
            .name("api.example.com", &[&[API]])
            .server(API, server)
            .server(LAMP, server);
        let network = Arc::new(world).network();
        let scripts = party.scripts();
        party.cx.update(|_, cx| {
            scripts.update(cx, |scripts, _| scripts.set_network(network));
        });
        party.sing("Moon");
        party.settle_scripts();
        party
    }

    /// Waits in real time. The clock of the app stands still.
    #[track_caller]
    fn wait_to_hear(&mut self, name: &str, text: &str) {
        let start = Instant::now();
        while !self.heard(name).ends_with(text) {
            WAITING.check(start.elapsed());
            std::thread::sleep(ms(2));
        }
    }

    #[track_caller]
    fn wait_for_requests(&mut self, server: &Server, count: usize) {
        let start = Instant::now();
        while server.heard.lock().unwrap().len() < count {
            WAITING.check(start.elapsed());
            std::thread::sleep(ms(2));
        }
    }
}

#[test]
fn the_question_names_each_place_and_what_can_be_sent() {
    let mut party = Party::with_plugins(&[]);
    let first = only_script("Sky", "top", &uses(), &loads(PLACE, 1));
    let offer = party.offer(&first);
    let place = "It can load from api.example.com and send there what it knows: your songs, which of them are sung, who sings, the scores, and what guests write";
    let home = "It can talk to devices on the home network, such as lamps, and tell them what it knows: your songs, which of them are sung, who sings, the scores, and what guests write";
    for line in [place, home] {
        assert!(offer.contains(&line.to_owned()), "{offer:?}");
    }
    party.press("enter");
    party.settle();
    // Another place is asked about again, and the one before is not new.
    let more = json!({
        "version": "2",
        "uses": {"network": ["api.example.com", "news.example.com"], "home": true},
    });
    let offer = party.offer(&only_script("Sky", "top", &more, &loads(PLACE, 1)));
    assert!(offer.contains(&place.to_owned()), "{offer:?}");
    let new = "New in this version: It can load from news.example.com and send there";
    assert!(offer.iter().any(|line| line.starts_with(new)), "{offer:?}");
}

#[test]
fn a_script_hears_what_it_loads() {
    let server = Server::with(true, &[ok("rain")]);
    let file = only_script("Sky", "top", &uses(), &loads(PLACE, 1));
    let mut party = Party::on_network(&file, &server);
    party.press_for_scripts("f1");
    party.wait_to_hear("Sky", "F1 200rain");
    // One that asked for nothing gets nothing.
    let other = only_script("Spy", "top", &json!({}), &loads(PLACE, 1));
    party.add_plugin(&other);
    party.press("escape escape escape");
    party.turn_script_off(&hash_of(&file));
    party.press_for_scripts("f1");
    party.wait_to_hear("Spy", "F1 place");
    assert_eq!(server.heard.lock().unwrap().len(), 1);
}

#[test]
fn no_line_and_no_key_waits_for_an_answer() {
    let (server, go) = holds();
    let file = only_script("Sky", "top", &uses(), &loads(PLACE, 1));
    let mut party = Party::on_network(&file, &server);
    party.press_for_scripts("f1");
    party.wait_for_requests(&server, 1);
    party.press_for_scripts("f2");
    // Neither does the next song, which does not take the answer away.
    party.sing("Sun");
    party.wait_to_hear("Sky", "F1 F2 line");
    go.send(()).unwrap();
    party.wait_to_hear("Sky", "200sun");
}

#[test]
fn nothing_comes_back_to_one_that_was_turned_off() {
    let (server, go) = holds();
    let file = only_script("Sky", "top", &uses(), &loads(PLACE, 1));
    let mut party = Party::on_network(&file, &server);
    party.press_for_scripts("f1");
    party.wait_for_requests(&server, 1);
    party.press(&command("shift-x"));
    assert_eq!(party.scripts_on(), [""; 0]);
    // Keys go nowhere now.
    party.press_for_scripts("f1");
    party.press(&command("shift-x"));
    party.settle();
    party.settle_scripts();
    party.press_for_scripts("f2");
    go.send(()).unwrap();
    party.press_for_scripts("f1");
    party.wait_for_requests(&server, 2);
    go.send(()).unwrap();
    party.wait_to_hear("Sky", "200sun");
    let heard = party.heard("Sky");
    assert!(heard.ends_with("F2 F1 200sun"), "{heard}");
    assert_eq!(server.heard.lock().unwrap().len(), 2);
}

#[test]
fn a_yes_that_is_taken_back_stops_what_is_on_its_way() {
    let (server, go) = holds();
    let file = only_script("Sky", "top", &uses(), &loads(PLACE, 1));
    let mut party = Party::on_network(&file, &server);
    party.press_for_scripts("f1");
    party.wait_for_requests(&server, 1);
    let allow = |party: &mut Party, wanted: &Use, is_allowed: bool| {
        party.act(|plugins, cx| {
            let sky = plugins.added()[0].clone();
            plugins.allow(&sky, wanted, is_allowed, cx);
        });
    };
    // One yes more stops nothing.
    allow(&mut party, &Use::Home, false);
    party.wait_to_hear("Sky", "F1 place");
    go.send(()).unwrap();
    party.press_for_scripts("f1");
    party.wait_for_requests(&server, 2);
    allow(&mut party, &Use::Home, true);
    go.send(()).unwrap();
    party.wait_to_hear("Sky", "F1 place F1 200sun");
    party.press_for_scripts("f1");
    party.wait_for_requests(&server, 3);
    // What has nothing to do with it changes nothing.
    allow(&mut party, &Use::Microphone, false);
    assert!(party.heard("Sky").ends_with("F1"));
    allow(
        &mut party,
        &Use::Network("api.example.com".to_owned()),
        false,
    );
    party.wait_to_hear("Sky", "F1 place");
    party.press_for_scripts("f1");
    party.wait_to_hear("Sky", "place F1 place");
    assert_eq!(server.heard.lock().unwrap().len(), 3);
}

#[test]
fn sixty_requests_go_out_in_a_minute() {
    let server = Server::with(true, &[ok("")]);
    // Five at a time, and nothing that is on its way when the next ones go.
    let file = only_script("Sky", "top", &uses(), &loads(PLACE, 5));
    let mut party = Party::on_network(&file, &server);
    for round in 1..=12 {
        party.press_for_scripts("f1");
        party.wait_for_requests(&server, 5 * round);
        party.wait_to_hear("Sky", "F1 200 200 200 200 200");
    }
    // It hears that once.
    party.press_for_scripts("f1");
    party.wait_to_hear("Sky", "F1 many");
    party.press_for_scripts("f1");
    party.wait_to_hear("Sky", "F1 many F1");
    assert_eq!(server.heard.lock().unwrap().len(), 60);
    party.cx.advance_clock(Duration::from_secs(60));
    party.press_for_scripts("f1");
    party.wait_to_hear("Sky", "F1 200 200 200 200 200");
    assert_eq!(server.heard.lock().unwrap().len(), 65);
}

#[test]
fn eight_are_on_their_way_at_most() {
    let (server, go) = holds();
    let file = only_script("Sky", "top", &uses(), &loads(PLACE, 8));
    let mut party = Party::on_network(&file, &server);
    party.press_for_scripts("f1");
    party.wait_for_requests(&server, 1);
    assert!(party.heard("Sky").ends_with("F1"));
    // Turned off and on again, those before still count.
    party.press(&command("shift-x"));
    party.press(&command("shift-x"));
    party.settle();
    party.settle_scripts();
    party.press_for_scripts("f1");
    party.wait_to_hear("Sky", "many many many many many many");
    drop(go);
}

#[test]
fn take_pictures() {
    for (code, room) in [("en", plugins_page::english()), ("th", Arc::default())] {
        let (mut party, mut screen) = drawn_party_in(two_songs(), room);
        let uses = json!({"uses": {"network": ["api.example.com"], "home": true}});
        party.offer(&only_script("Weather", "top", &uses, &loads(PLACE, 1)));
        let save = |party: &mut Party, screen: &mut OffScreenApp, name: &str| {
            party.cx.run_until_parked();
            let window = party.cx.windows()[0];
            let image = screen.capture_screenshot(window).unwrap();
            let [width, height] = [image.size().width.0 as u32, image.size().height.0 as u32];
            let mut bytes = image.into_bytes();
            bytes
                .chunks_exact_mut(4)
                .for_each(|pixel| pixel.swap(0, 2));
            let image = image::RgbaImage::from_raw(width, height, bytes).unwrap();
            fs::create_dir_all("/tmp/shots").unwrap();
            image.save(format!("/tmp/shots/{code}-{name}.png")).unwrap();
        };
        save(&mut party, &mut screen, "question");
        party.press("down down down down down down");
        save(&mut party, &mut screen, "question-below");
        party.press("enter");
        party.settle();
        party.press("enter down");
        save(&mut party, &mut screen, "page");
    }
}
