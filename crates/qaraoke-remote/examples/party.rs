//! A party without the app, to try a page or a phone with: `cargo run -p qaraoke-remote --example party`.
//!
//! The songs are made up. With `-- --alone` only this computer can join.

use std::{env, error::Error, path::Path, sync::mpsc};

use qaraoke_remote::{Party, Place, Queue, Remote, Song};

struct MadeUp {
    songs: Vec<Song>,
    queue: Queue,
    next_id: u64,
}

fn main() -> Result<(), Box<dyn Error>> {
    let (sender, asks) = mpsc::channel();
    let ask = move |ask| _ = sender.send(ask);
    let remote = if env::args().any(|argument| argument == "--alone") {
        Remote::start_alone(ask)?
    } else {
        Remote::start(ask)?
    };
    println!("{}api/queue", remote.address());

    let song = |number| Song {
        path: format!("{number}.kar").into(),
        title: format!("เพลงที่ {number}"),
        artist: (number % 3 > 0).then(|| format!("Artist {}", number % 7)),
    };
    let mut party = MadeUp {
        songs: (1..=200).map(song).collect(),
        queue: Queue::default(),
        next_id: 0,
    };
    for ask in asks {
        ask.answer(&mut party);
        println!("{} phones, {:?}", remote.phones(), party.queue);
    }
    Ok(())
}

impl Party for MadeUp {
    fn search(&self, text: &str, most: usize) -> Vec<Song> {
        let songs = self.songs.iter();
        let found = songs.filter(|song| song.title.contains(text));
        found.take(most).cloned().collect()
    }

    fn queue(&self) -> Queue {
        self.queue.clone()
    }

    fn add(&mut self, song: &Path, singer: &str) -> Option<u64> {
        let song = self.songs.iter().find(|it| it.path == song)?;
        self.next_id += 1;
        let place = Place {
            id: self.next_id,
            title: song.title.clone(),
            artist: song.artist.clone(),
            singer: Some(singer.to_owned()),
        };
        // The first one goes on the stage, as in the app.
        if self.queue.on.is_none() {
            self.queue.on = Some(place);
        } else {
            self.queue.waiting.push(place);
        }
        Some(self.next_id)
    }

    fn remove(&mut self, id: u64) {
        self.queue.waiting.retain(|place| place.id != id);
    }
}
