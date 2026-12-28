//! What the guests did: the songs they were shown, and whose the ones in the queue are.

use std::{
    collections::HashMap,
    net::Ipv4Addr,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use crate::{
    http::{Refusal, Response},
    party::{Party, Place, Queue, Song},
    wish::{Key, Wish},
};

/// The songs in one answer to a search, and the places in one answer with the queue.
const SONGS: usize = 50;
const PLACES: usize = 200;
/// The songs of one phone that wait, and of all phones.
const FOR_EACH: usize = 3;
const FOR_ALL: usize = 60;
/// The longest text in an answer, in characters. A file can have a title of any length.
const TEXT: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Guest {
    pub key: Key,
    pub address: Ipv4Addr,
}

struct Added {
    id: u64,
    guest: Guest,
}

/// It is only used on the thread of the party. So a song and its guest are never apart.
#[derive(Default)]
pub(crate) struct Guests {
    /// The place of a song here is its number. It keeps that until the server is gone, also when a scan
    /// puts the library in another order. So this is never longer than all songs that were there.
    shown: Vec<PathBuf>,
    numbers: HashMap<PathBuf, usize>,
    added: Vec<Added>,
}

impl Guests {
    pub fn grant(
        &mut self,
        wish: &Wish,
        guest: Guest,
        party: &mut dyn Party,
    ) -> Result<Response, Refusal> {
        match wish {
            Wish::Search(text) => {
                let mut songs = party.search(text, SONGS);
                songs.truncate(SONGS);
                let songs: Vec<_> = songs.iter().map(|song| self.show(song)).collect();
                return Ok(Response::new(&json!({ "songs": songs })));
            }
            Wish::Queue => {}
            Wish::Add { song, singer } => self.add(*song, singer, guest, party)?,
            Wish::TakeBack(id) => self.take_back(*id, guest, party)?,
        }
        Ok(self.show_queue(&party.queue(), guest))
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
        // A phone with a new address or a new key is still the same phone.
        let is_same = |it: &&Added| it.guest.key == guest.key || it.guest.address == guest.address;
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

    fn is_from(&self, id: u64, guest: Guest) -> bool {
        let mut added = self.added.iter();
        added.any(|it| it.id == id && it.guest.key == guest.key)
    }

    fn show_queue(&self, queue: &Queue, guest: Guest) -> Response {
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
        Response::new(&json!({ "on": queue.on.as_ref().map(show), "waiting": waiting }))
    }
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
    use crate::{http::Request, test_party::TestParty};

    fn guest(number: u8) -> Guest {
        let key = format!("{number:032x}");
        let headers = [("qaraoke-phone", &*key)];
        Guest {
            key: Key::read(&Request::made("GET", "", &headers, b"")).unwrap(),
            address: Ipv4Addr::new(192, 168, 1, number),
        }
    }

    fn add(song: usize) -> Wish {
        Wish::Add {
            song,
            singer: "Aek".to_owned(),
        }
    }

    fn answer(guests: &mut Guests, wish: &Wish, guest: Guest, party: &mut TestParty) -> Value {
        guests.grant(wish, guest, party).unwrap().json()
    }

    /// A party where the songs have their numbers, 0 for the first one.
    fn shown(songs: usize) -> (Guests, TestParty) {
        let (mut guests, mut party) = (Guests::default(), TestParty::new(songs));
        answer(
            &mut guests,
            &Wish::Search(String::new()),
            guest(1),
            &mut party,
        );
        (guests, party)
    }

    #[test]
    fn a_search_shows_songs_without_their_paths() {
        let (mut guests, mut party) = shown(60);
        let songs = answer(
            &mut guests,
            &Wish::Search("Song 5".into()),
            guest(1),
            &mut party,
        );
        // The songs 50 to 59 were not shown before.
        let first = json!({ "song": 5, "title": "Song 5", "artist": "Artist" });
        let second = json!({ "song": 50, "title": "Song 50", "artist": "Artist" });
        assert_eq!(songs["songs"][0], first);
        assert_eq!(songs["songs"][1], second);
        assert_eq!(songs["songs"].as_array().unwrap().len(), 11);
        assert!(!songs.to_string().contains("secret"));
        let all = answer(
            &mut guests,
            &Wish::Search(String::new()),
            guest(1),
            &mut party,
        );
        assert_eq!(all["songs"].as_array().unwrap().len(), SONGS);
    }

    #[test]
    fn a_number_stays_with_its_song() {
        let (mut guests, mut party) = shown(3);
        party.songs.remove(0);
        answer(
            &mut guests,
            &Wish::Search(String::new()),
            guest(1),
            &mut party,
        );
        let queue = answer(&mut guests, &add(1), guest(1), &mut party);
        assert_eq!(queue["waiting"][0]["title"], "Song 1");
        // The first one is gone, and nobody saw a fourth one.
        for song in [0, 3, usize::MAX] {
            let refused = guests.grant(&add(song), guest(1), &mut party);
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
        let queue = answer(&mut guests, &Wish::Queue, guest(1), &mut party);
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
                guests.grant(&Wish::TakeBack(id), neighbour, &mut party),
                refused
            );
        }
        assert_eq!(
            guests.grant(&Wish::TakeBack(2), guest(1), &mut party),
            refused
        );
        party.start_next();
        assert_eq!(
            guests.grant(&Wish::TakeBack(0), guest(1), &mut party),
            refused
        );
        assert_eq!(party.titles(), ["Song 0", "Song 1", "Song 2"]);
        // The phone got another address in the meantime.
        let moved = Guest {
            address: guest(9).address,
            ..guest(1)
        };
        let queue = answer(&mut guests, &Wish::TakeBack(1), moved, &mut party);
        assert_eq!(queue["waiting"].as_array().unwrap().len(), 1);
        assert_eq!(party.titles(), ["Song 0", "Song 2"]);
        assert_eq!(guests.grant(&Wish::TakeBack(1), moved, &mut party), refused);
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
                guests.grant(&add(3), phone, &mut party),
                Err(Refusal::Songs)
            );
        }
        answer(&mut guests, &add(3), guest(2), &mut party);
        // The one on the stage does not wait.
        party.start_next();
        answer(&mut guests, &add(4), guest(1), &mut party);
        assert_eq!(
            guests.grant(&add(4), guest(1), &mut party),
            Err(Refusal::Songs)
        );
        answer(&mut guests, &Wish::TakeBack(1), guest(1), &mut party);
        answer(&mut guests, &add(4), guest(1), &mut party);
    }

    #[test]
    fn sixty_songs_of_all_phones_wait() {
        let (mut guests, mut party) = shown(1);
        for number in 0..60 {
            answer(&mut guests, &add(0), guest(number), &mut party);
        }
        assert_eq!(
            guests.grant(&add(0), guest(60), &mut party),
            Err(Refusal::Songs)
        );
        party.start_next();
        answer(&mut guests, &add(0), guest(60), &mut party);
    }

    #[test]
    fn long_answers_are_cut() {
        let (mut guests, mut party) = shown(1);
        party.songs[0].title = "น้".repeat(101);
        let songs = answer(
            &mut guests,
            &Wish::Search(String::new()),
            guest(1),
            &mut party,
        );
        assert_eq!(songs["songs"][0]["title"], "น้".repeat(100));
        for _ in 0..201 {
            party.add_at_computer("Song");
        }
        let queue = answer(&mut guests, &Wish::Queue, guest(1), &mut party);
        assert_eq!(queue["waiting"].as_array().unwrap().len(), PLACES);
    }
}
