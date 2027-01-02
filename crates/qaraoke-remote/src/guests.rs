//! What the guests did: the songs they were shown, whose the ones in the queue are, and who sent a message a moment ago.

use std::{
    collections::{HashMap, VecDeque},
    net::Ipv4Addr,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{
    http::{Refusal, Response},
    party::{Message, Panel, Party, Place, Queue, Song},
    wish::{Key, PartyWish},
};

/// The songs in one answer to a search, and the places in one answer with the queue.
pub(crate) const SONGS: usize = 50;
const PLACES: usize = 200;
/// The songs of one phone that wait, and of all phones.
const FOR_EACH: usize = 3;
const FOR_ALL: usize = 60;
/// The time between two messages of one phone.
const MESSAGE_PAUSE: Duration = Duration::from_secs(5);
/// The messages of all phones in any minute.
const MESSAGES: usize = 60;
const MINUTE: Duration = Duration::from_secs(60);
/// The longest text in an answer, in characters. A file can have a title of any length.
const TEXT: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Guest {
    pub key: Key,
    pub address: Ipv4Addr,
}

impl Guest {
    /// A phone with a new address or a new key is still the same phone.
    fn is_same(self, other: Self) -> bool {
        self.key == other.key || self.address == other.address
    }
}

struct Added {
    id: u64,
    guest: Guest,
}

/// Songs are only added and taken back on the thread of the party. So a song and its guest are never apart.
#[derive(Default)]
pub(crate) struct Guests {
    /// The place of a song here is its number. It keeps that until the server is gone, also when a scan
    /// puts the library in another order. So this is never longer than all songs that were there.
    shown: Vec<PathBuf>,
    numbers: HashMap<PathBuf, usize>,
    added: Vec<Added>,
    /// The messages of the last minute, the first one first.
    sent: VecDeque<(Guest, Instant)>,
}

impl Guests {
    pub fn grant(
        &mut self,
        wish: &PartyWish,
        guest: Guest,
        now: Instant,
        party: &mut dyn Party,
    ) -> Result<Response, Refusal> {
        match wish {
            PartyWish::Queue => {}
            PartyWish::Add { song, singer } => self.add(*song, singer, guest, party)?,
            PartyWish::TakeBack(id) => self.take_back(*id, guest, party)?,
            PartyWish::Tell(message) => {
                self.tell(message, guest, now, party)?;
                return Ok(Response::new(&json!({})));
            }
        }
        Ok(self.show_queue(&party.queue(), &party.panels(), guest))
    }

    /// The answer to a search that found these songs.
    pub fn show_songs(&mut self, songs: &[Song]) -> Response {
        let songs: Vec<_> = songs
            .iter()
            .take(SONGS)
            .map(|song| self.show(song))
            .collect();
        Response::new(&json!({ "songs": songs }))
    }

    fn show(&mut self, song: &Song) -> Value {
        let number = self.number(&song.path);
        json!({
            "song": number,
            "title": short(&song.title),
            "artist": song.artist.as_deref().map(short),
        })
    }

    fn number(&mut self, path: &Path) -> usize {
        if let Some(number) = self.numbers.get(path) {
            return *number;
        }
        let number = self.shown.len();
        self.shown.push(path.to_owned());
        self.numbers.insert(path.to_owned(), number);
        number
    }

    fn add(
        &mut self,
        song: usize,
        singer: &str,
        guest: Guest,
        party: &mut dyn Party,
    ) -> Result<(), Refusal> {
        let path = self.shown.get(song).ok_or(Refusal::NotFound)?;
        let queue = party.queue();
        // Songs that were sung, or that somebody removed at the computer.
        self.added
            .retain(|it| is_in(queue.on.iter().chain(&queue.waiting), it.id));
        let waiting = || self.added.iter().filter(|it| is_in(&queue.waiting, it.id));
        let is_same = |it: &&Added| it.guest.is_same(guest);
        if waiting().filter(is_same).count() >= FOR_EACH || waiting().count() >= FOR_ALL {
            return Err(Refusal::Songs);
        }
        let id = party.add(path, singer).ok_or(Refusal::NotFound)?;
        self.added.push(Added { id, guest });
        Ok(())
    }

    /// Only the key counts here: behind some routers, several phones have the same address.
    fn take_back(&mut self, id: u64, guest: Guest, party: &mut dyn Party) -> Result<(), Refusal> {
        // The one on the stage does not wait any more.
        if !self.is_from(id, guest) || !is_in(&party.queue().waiting, id) {
            return Err(Refusal::NotFound);
        }
        party.remove(id);
        Ok(())
    }

    /// Only what was handed over counts for the limits.
    fn tell(
        &mut self,
        message: &Message,
        guest: Guest,
        now: Instant,
        party: &mut dyn Party,
    ) -> Result<(), Refusal> {
        if !party.panels().iter().any(|panel| panel.takes(message)) {
            return Err(Refusal::NotFound);
        }
        let left = self.time_until_next(guest, now);
        if !left.is_zero() {
            return Err(Refusal::Wait(left.as_millis().div_ceil(1000) as u64));
        }
        if !party.tell(message) {
            return Err(Refusal::Busy);
        }
        self.sent.push_back((guest, now));
        Ok(())
    }

    /// How long this phone has to wait before it may send a message.
    fn time_until_next(&mut self, guest: Guest, now: Instant) -> Duration {
        self.sent.retain(|(_, sent)| *sent + MINUTE > now);
        let mut latest = self.sent.iter().rev();
        let own = latest.find(|(it, _)| it.is_same(guest));
        let own = own.map(|(_, sent)| *sent + MESSAGE_PAUSE);
        let first = self.sent.front().filter(|_| self.sent.len() >= MESSAGES);
        let all = first.map(|(_, sent)| *sent + MINUTE);
        let until = own.max(all);
        until.map_or(Duration::ZERO, |until| until.saturating_duration_since(now))
    }

    fn is_from(&self, id: u64, guest: Guest) -> bool {
        let mut added = self.added.iter();
        added.any(|it| it.id == id && it.guest.key == guest.key)
    }

    fn show_queue(&self, queue: &Queue, panels: &[Panel], guest: Guest) -> Response {
        let show = |place: &Place| {
            json!({
                "id": place.id,
                "title": short(&place.title),
                "artist": place.artist.as_deref().map(short),
                "singer": place.singer.as_deref().map(short),
                "mine": self.is_from(place.id, guest),
            })
        };
        let waiting: Vec<_> = queue.waiting.iter().take(PLACES).map(show).collect();
        let mut answer = json!({ "on": queue.on.as_ref().map(show), "waiting": waiting });
        // Without any, the answer has nothing about them.
        if !panels.is_empty() {
            answer["panels"] = panels.iter().map(show_panel).collect();
        }
        Response::new(&answer)
    }
}

fn show_panel(panel: &Panel) -> Value {
    json!({
        "id": panel.id,
        "name": { "th": panel.thai, "en": panel.english },
        "buttons": panel.buttons,
        "write": panel.write,
    })
}

fn is_in<'a>(places: impl IntoIterator<Item = &'a Place>, id: u64) -> bool {
    places.into_iter().any(|place| place.id == id)
}

fn short(text: &str) -> &str {
    let end = text.char_indices().nth(TEXT).map(|(end, _)| end);
    end.map_or(text, |end| &text[..end])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{http::Request, party::Sent, test_party::TestParty};

    fn guest(number: u8) -> Guest {
        let key = format!("{number:032x}");
        let headers = [("qaraoke-phone", &*key)];
        Guest {
            key: Key::read(&Request::made("GET", "", &headers, b"")).unwrap(),
            address: Ipv4Addr::new(192, 168, 1, number),
        }
    }

    fn add(song: usize) -> PartyWish {
        PartyWish::Add {
            song,
            singer: "Aek".to_owned(),
        }
    }

    fn answer(guests: &mut Guests, wish: &PartyWish, guest: Guest, party: &mut TestParty) -> Value {
        guests
            .grant(wish, guest, Instant::now(), party)
            .unwrap()
            .json()
    }

    fn search(guests: &mut Guests, text: &str, party: &TestParty) -> Value {
        guests.show_songs(&party.search(text)).json()
    }

    /// A party where the songs have their numbers, 0 for the first one.
    fn shown(songs: usize) -> (Guests, TestParty) {
        let (mut guests, party) = (Guests::default(), TestParty::new(songs));
        search(&mut guests, "", &party);
        (guests, party)
    }

    #[test]
    fn a_search_shows_songs_without_their_paths() {
        let (mut guests, party) = shown(60);
        let songs = search(&mut guests, "Song 5", &party);
        // The songs 50 to 59 were not shown before.
        let first = json!({ "song": 5, "title": "Song 5", "artist": "Artist" });
        let second = json!({ "song": 50, "title": "Song 50", "artist": "Artist" });
        assert_eq!(songs["songs"][0], first);
        assert_eq!(songs["songs"][1], second);
        assert_eq!(songs["songs"].as_array().unwrap().len(), 11);
        assert!(!songs.to_string().contains("secret"));
        let all = search(&mut guests, "", &party);
        assert_eq!(all["songs"].as_array().unwrap().len(), SONGS);
    }

    #[test]
    fn a_number_stays_with_its_song() {
        let (mut guests, mut party) = shown(3);
        party.songs.remove(0);
        search(&mut guests, "", &party);
        let queue = answer(&mut guests, &add(1), guest(1), &mut party);
        assert_eq!(queue["waiting"][0]["title"], "Song 1");
        // The first one is gone, and nobody saw a fourth one.
        for song in [0, 3, usize::MAX] {
            let refused = guests.grant(&add(song), guest(1), Instant::now(), &mut party);
            assert_eq!(refused, Err(Refusal::NotFound));
        }
        assert_eq!(party.queue.waiting.len(), 1);
    }

    #[test]
    fn a_guest_sees_the_queue_and_which_songs_are_theirs() {
        let (mut guests, mut party) = shown(3);
        answer(&mut guests, &add(0), guest(1), &mut party);
        answer(&mut guests, &add(1), guest(2), &mut party);
        party.start_next();
        party.add_at_computer("Song 2");
        let queue = answer(&mut guests, &PartyWish::Queue, guest(1), &mut party);
        let place = |id, title, singer, mine| json!({ "id": id, "title": title, "artist": "Artist", "singer": singer, "mine": mine });
        let expected = json!({
            "on": place(0, "Song 0", Some("Aek"), true),
            "waiting": [
                place(1, "Song 1", Some("Aek"), false),
                place(2, "Song 2", None, false),
            ],
        });
        assert_eq!(queue, expected);
    }

    #[test]
    fn a_song_on_the_stage_stays_theirs_when_they_add_another() {
        let (mut guests, mut party) = shown(2);
        answer(&mut guests, &add(0), guest(1), &mut party);
        party.start_next();
        let queue = answer(&mut guests, &add(1), guest(1), &mut party);
        assert_eq!(queue["on"]["mine"], true);
        assert_eq!(queue["waiting"][0]["mine"], true);
        // It is forgotten when it was sung.
        party.start_next();
        answer(&mut guests, &add(1), guest(1), &mut party);
        assert_eq!(guests.added.len(), 2);
    }

    #[test]
    fn a_guest_takes_back_only_their_own() {
        let (mut guests, mut party) = shown(3);
        answer(&mut guests, &add(0), guest(1), &mut party);
        answer(&mut guests, &add(1), guest(1), &mut party);
        party.add_at_computer("Song 2");
        // The same router, and another phone behind it.
        let neighbour = Guest {
            address: guest(1).address,
            ..guest(2)
        };
        let refused = Err(Refusal::NotFound);
        for id in [0, 1, 2, 9] {
            assert_eq!(
                guests.grant(
                    &PartyWish::TakeBack(id),
                    neighbour,
                    Instant::now(),
                    &mut party
                ),
                refused
            );
        }
        assert_eq!(
            guests.grant(
                &PartyWish::TakeBack(2),
                guest(1),
                Instant::now(),
                &mut party
            ),
            refused
        );
        party.start_next();
        assert_eq!(
            guests.grant(
                &PartyWish::TakeBack(0),
                guest(1),
                Instant::now(),
                &mut party
            ),
            refused
        );
        assert_eq!(party.titles(), ["Song 0", "Song 1", "Song 2"]);
        // The phone got another address in the meantime.
        let moved = Guest {
            address: guest(9).address,
            ..guest(1)
        };
        let queue = answer(&mut guests, &PartyWish::TakeBack(1), moved, &mut party);
        assert_eq!(queue["waiting"].as_array().unwrap().len(), 1);
        assert_eq!(party.titles(), ["Song 0", "Song 2"]);
        assert_eq!(
            guests.grant(&PartyWish::TakeBack(1), moved, Instant::now(), &mut party),
            refused
        );
    }

    #[test]
    fn three_songs_of_a_phone_wait() {
        let (mut guests, mut party) = shown(5);
        for song in 0..3 {
            answer(&mut guests, &add(song), guest(1), &mut party);
        }
        let new_key = Guest {
            address: guest(1).address,
            ..guest(2)
        };
        let new_address = Guest {
            address: guest(2).address,
            ..guest(1)
        };
        for phone in [guest(1), new_key, new_address] {
            assert_eq!(
                guests.grant(&add(3), phone, Instant::now(), &mut party),
                Err(Refusal::Songs)
            );
        }
        answer(&mut guests, &add(3), guest(2), &mut party);
        // The one on the stage does not wait.
        party.start_next();
        answer(&mut guests, &add(4), guest(1), &mut party);
        assert_eq!(
            guests.grant(&add(4), guest(1), Instant::now(), &mut party),
            Err(Refusal::Songs)
        );
        answer(&mut guests, &PartyWish::TakeBack(1), guest(1), &mut party);
        answer(&mut guests, &add(4), guest(1), &mut party);
    }

    #[test]
    fn sixty_songs_of_all_phones_wait() {
        let (mut guests, mut party) = shown(1);
        for number in 0..60 {
            answer(&mut guests, &add(0), guest(number), &mut party);
        }
        assert_eq!(
            guests.grant(&add(0), guest(60), Instant::now(), &mut party),
            Err(Refusal::Songs)
        );
        party.start_next();
        answer(&mut guests, &add(0), guest(60), &mut party);
    }

    #[test]
    fn long_answers_are_cut() {
        let (mut guests, mut party) = shown(1);
        party.songs[0].title = "น้".repeat(101);
        let songs = search(&mut guests, "", &party);
        assert_eq!(songs["songs"][0]["title"], "น้".repeat(100));
        for _ in 0..201 {
            party.add_at_computer("Song");
        }
        let queue = answer(&mut guests, &PartyWish::Queue, guest(1), &mut party);
        assert_eq!(queue["waiting"].as_array().unwrap().len(), PLACES);
    }

    const START_OF_TEAMS: u64 = 7;

    /// A party with two teams to press for, and a second panel to write to.
    fn with_panels() -> (Guests, TestParty) {
        let (guests, mut party) = shown(1);
        let teams = Panel {
            id: START_OF_TEAMS,
            thai: "สองทีม".to_owned(),
            english: "Two teams".to_owned(),
            buttons: vec!["ส้ม".to_owned(), "ฟ้า".to_owned()],
            write: false,
        };
        let wall = Panel {
            id: START_OF_TEAMS + 1,
            write: true,
            ..Panel::default()
        };
        party.panels = vec![teams, wall];
        (guests, party)
    }

    fn message(to: u64, what: Sent) -> PartyWish {
        let name = "Aek".to_owned();
        PartyWish::Tell(Message { to, name, what })
    }

    fn press(button: &str) -> PartyWish {
        message(START_OF_TEAMS, Sent::Button(button.to_owned()))
    }

    #[test]
    fn the_queue_has_panels_only_when_there_are_some() {
        let (mut guests, mut party) = with_panels();
        let queue = answer(&mut guests, &PartyWish::Queue, guest(1), &mut party);
        let expected = json!([
            {"id": 7, "name": {"th": "สองทีม", "en": "Two teams"}, "buttons": ["ส้ม", "ฟ้า"], "write": false},
            {"id": 8, "name": {"th": "", "en": ""}, "buttons": [], "write": true},
        ]);
        assert_eq!(queue["panels"], expected);
        party.panels.clear();
        let queue = answer(&mut guests, &PartyWish::Queue, guest(1), &mut party);
        assert_eq!(queue, json!({"on": null, "waiting": []}));
    }

    #[test]
    fn a_message_goes_to_a_panel_that_takes_it() {
        let (mut guests, mut party) = with_panels();
        let text = || Sent::Text("hello".to_owned());
        for wrong in [
            press("แดง"),
            message(7, text()),
            message(8, Sent::Button("ส้ม".to_owned())),
            message(9, text()),
        ] {
            let refused = guests.grant(&wrong, guest(1), Instant::now(), &mut party);
            assert_eq!(refused, Err(Refusal::NotFound), "{wrong:?}");
        }
        assert!(party.told.is_empty());
        // Nothing of that counts, and the answer has no queue.
        let sent = answer(&mut guests, &press("ส้ม"), guest(1), &mut party);
        assert_eq!(sent, json!({}));
        answer(&mut guests, &message(8, text()), guest(2), &mut party);
        let told: Vec<_> = party.told.iter().map(|it| (it.to, &*it.name)).collect();
        assert_eq!(told, [(7, "Aek"), (8, "Aek")]);
        assert_eq!(party.told[1].what, text());
        // It is off a moment later.
        party.panels.clear();
        let late = guests.grant(&press("ส้ม"), guest(3), Instant::now(), &mut party);
        assert_eq!(late, Err(Refusal::NotFound));
    }

    #[test]
    fn a_phone_sends_one_message_in_five_seconds() {
        let (mut guests, mut party) = with_panels();
        let start = Instant::now();
        let mut send = |ms: u64, guest| {
            let now = start + Duration::from_millis(ms);
            guests.grant(&press("ส้ม"), guest, now, &mut party).err()
        };
        assert_eq!(send(0, guest(1)), None);
        let new_key = Guest {
            address: guest(1).address,
            ..guest(2)
        };
        let new_address = Guest {
            address: guest(2).address,
            ..guest(1)
        };
        for (ms, seconds) in [(0, 5), (1, 5), (1000, 4), (4001, 1), (4999, 1)] {
            for phone in [guest(1), new_key, new_address] {
                assert_eq!(send(ms, phone), Some(Refusal::Wait(seconds)), "{ms}");
            }
        }
        assert_eq!(send(4999, guest(3)), None);
        // What was refused does not make it longer.
        assert_eq!(send(5000, guest(1)), None);
        assert_eq!(send(5001, guest(1)), Some(Refusal::Wait(5)));
    }

    #[test]
    fn all_phones_send_sixty_messages_in_any_minute() {
        let (mut guests, mut party) = with_panels();
        let start = Instant::now();
        let mut send = |ms: u64, number| {
            let now = start + Duration::from_millis(ms);
            let sent = guests.grant(&press("ส้ม"), guest(number), now, &mut party);
            sent.err()
        };
        for number in 0..60 {
            assert_eq!(send(u64::from(number) * 100, number), None);
        }
        assert_eq!(send(6000, 60), Some(Refusal::Wait(54)));
        // Its own last one was a moment ago, and the minute is longer.
        assert_eq!(send(6000, 59), Some(Refusal::Wait(54)));
        assert_eq!(send(59_999, 60), Some(Refusal::Wait(1)));
        assert_eq!(send(60_000, 60), None);
        // The second one was a tenth of a second later.
        assert_eq!(send(60_000, 61), Some(Refusal::Wait(1)));
        assert_eq!(send(60_100, 61), None);
    }

    #[test]
    fn a_message_that_nobody_had_time_for_does_not_count() {
        let (mut guests, mut party) = with_panels();
        party.is_busy = true;
        let now = Instant::now();
        for _ in 0..2 {
            let refused = guests.grant(&press("ส้ม"), guest(1), now, &mut party);
            assert_eq!(refused, Err(Refusal::Busy));
        }
        party.is_busy = false;
        assert!(
            guests
                .grant(&press("ส้ม"), guest(1), now, &mut party)
                .is_ok()
        );
        assert_eq!(party.told.len(), 1);
    }
}
