//! A party without the app, to try a page or a phone with: `cargo run -p qaraoke-remote --example party`.
//!
//! The songs are made up. With `-- --alone` only this computer can join. Enter ends the song on the stage.

use std::{env, error::Error, io, path::Path, sync::mpsc, thread};

use qaraoke_remote::{Ask, Party, Place, Queue, Remote, Song};

struct MadeUp {
    songs: Vec<Song>,
    queue: Queue,
    next_id: u64,
}

fn main() -> Result<(), Box<dyn Error>> {
    let (sender, events) = mpsc::channel();
    let ask = {
        let sender = sender.clone();
        move |ask| _ = sender.send(Some(ask))
    };
    let remote = if env::args().any(|argument| argument == "--alone") {
        Remote::start_alone(ask)?
    } else {
        Remote::start(ask)?
    };
    println!("{}", remote.address());
    thread::spawn(move || {
        for _ in io::stdin().lines() {
            let _ = sender.send(None);
        }
    });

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
    for event in events {
        match event {
            Some(Ask::Search(search)) => search.answer(|text, most| party.search(text, most)),
            Some(Ask::Party(ask)) => ask.answer(&mut party),
            None => party.end_song(),
        }
        println!("{} phones, {:?}", remote.phones(), party.queue);
    }
    Ok(())
}

impl MadeUp {
    fn end_song(&mut self) {
        let waiting = &mut self.queue.waiting;
        self.queue.on = (!waiting.is_empty()).then(|| waiting.remove(0));
    }

    fn search(&self, text: &str, most: usize) -> Vec<Song> {
        let songs = self.songs.iter();
        let found = songs.filter(|song| song.title.contains(text));
        found.take(most).cloned().collect()
    }
}

impl Party for MadeUp {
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
