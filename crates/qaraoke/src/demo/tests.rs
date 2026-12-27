use std::{collections::BTreeSet, path::PathBuf, time::Duration};

use qaraoke_song::{Channel, Encoding, Message, Song};

use super::*;
use crate::{reader::read_song, words};

/// A folder for one test, gone at the end.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let name = format!("qaraoke-demo-{name}-{}", std::process::id());
        Self(std::env::temp_dir().join(name))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn read(name: &str) -> (Song, crate::reader::Melody) {
    let folder = Folder::new(name);
    write(&folder.0).unwrap();
    read_song(&folder.0.join(FILE_NAME), None).unwrap()
}

#[test]
fn its_names_are_the_same_everywhere() {
    let (song, _) = read("names");
    assert_eq!(song.title, "Auld Lang Syne");
    assert_eq!(song.artist.as_deref(), Some("Robert Burns"));
    assert_eq!(song.encoding, Encoding::Utf8);
    assert_eq!(FILE_NAME, format!("{}.kar", song.title));
    assert!(words::TRY_DEMO.contains(&song.title));
}

#[test]
fn the_words_are_the_ones_of_burns() {
    let chorus = "\
For auld lang syne, my jo,
For auld lang syne,
We'll tak' a cup o' kindness yet,
For auld lang syne.";
    let verses = [
        "\
Should auld acquaintance be forgot,
And never brought to mind?
Should auld acquaintance be forgot,
And auld lang syne!",
        "\
We twa hae run about the braes,
And pou'd the gowans fine;
But we've wander'd mony a weary fit,
Sin' auld lang syne.",
        "\
And there's a hand, my trusty fiere!
And gie's a hand o' thine!
And we'll tak' a right gude-willie waught,
For auld lang syne.",
    ];
    let (song, _) = read("words");
    let lines: Vec<_> = song.lyrics.iter().map(|line| line.text()).collect();
    let all = verses.map(|verse| format!("{verse}\n{chorus}")).join("\n");
    assert_eq!(lines, all.lines().collect::<Vec<_>>());
}

#[test]
fn a_band_plays_and_the_guide_melody_follows_the_words() {
    let (song, melody) = read("band");
    let channel = |number| Channel::from_number(number).unwrap();
    let is_note = |message| matches!(message, Message::NoteOn { .. });
    let notes = song.music.events().iter().filter(|e| is_note(e.message));
    let playing: BTreeSet<_> = notes.clone().map(|e| e.channel.number()).collect();
    // Guitar, bass, strings, guide melody, bells and drums.
    assert_eq!(playing, BTreeSet::from([1, 2, 3, 4, 5, 10]));
    assert_eq!(melody.guess, Some(channel(4)));

    // Each syllable is sung together with a note of the guide melody.
    let guide = notes.filter(|e| e.channel == channel(4));
    let guide: BTreeSet<_> = guide.map(|e| e.time).collect();
    for line in &song.lyrics {
        for character in line.characters() {
            assert!(guide.contains(&character.start), "{}", line.text());
        }
    }
}

/// Nobody waits long for the first word, and the song is as long as a song is.
#[test]
fn the_words_come_soon() {
    let (song, _) = read("time");
    let first = song.lyrics[0].first_start();
    assert_eq!(first, Duration::from_secs(5));
    let length = song.music.duration().as_secs();
    assert!((120..180).contains(&length), "{length}");
}

#[test]
fn a_whole_file_is_left_alone_and_a_broken_one_is_made_again() {
    let folder = Folder::new("again");
    let path = folder.0.join(FILE_NAME);
    write(&folder.0).unwrap();
    let whole = fs::read(&path).unwrap();
    // Writing to it would fail now.
    let set_read_only = |is_read_only| {
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(is_read_only);
        fs::set_permissions(&path, permissions).unwrap();
    };
    set_read_only(true);
    let again = write(&folder.0);
    set_read_only(false);
    again.unwrap();

    fs::write(&path, &whole[..whole.len() / 2]).unwrap();
    write(&folder.0).unwrap();
    assert_eq!(fs::read(&path).unwrap(), whole);
}
