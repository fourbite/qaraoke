use std::{fs, io, time::Duration};

use midly::{Format, MetaMessage, Smf, TrackEventKind};

use super::*;
use crate::{
    Encoding, MidiError, Song, SongFiles,
    test_files::{Folder, LYRIC, QUARTER, TEXT, TRACK_NAME, Text, cur, file, lines, song},
};

const END: &[u8] = &[0xFF, 0x2F, 0];
/// The bytes before the first track.
const HEADER: usize = 14;
const NOTE: &[(u32, &[u8])] = &[(0, &[0x90, 60, 100]), (9_000, &[0x80, 60, 0]), (0, END)];

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// One syllable each, with its start in milliseconds.
fn line(syllables: &[(u64, &str)]) -> LyricLine {
    LyricLine::new(syllables.iter().map(|(at, text)| (ms(*at), *text))).unwrap()
}

/// Saves a song with these words and the music of a file with these bytes. Gives the bytes of the new one.
fn save(music: &[u8], lyrics: &[LyricLine]) -> Result<Vec<u8>, Problem> {
    let folder = Folder::new();
    let new = NewKar {
        title: "เพลง",
        artist: Some("นักร้อง"),
        language: Some(Language::Thai),
        lyrics,
    };
    let path = folder.0.join("new.kar");
    let length = length_of(music);
    new.save(&folder.add("music.mid", music), length, &path)
        .map_err(|error| error.problem)?;
    Ok(fs::read(path).unwrap())
}

/// Zero for a file without music.
fn length_of(music: &[u8]) -> Duration {
    Music::from_midi(music).map_or(Duration::ZERO, |music| music.duration())
}

fn read(bytes: &[u8]) -> Song {
    let folder = Folder::new();
    let path = folder.add("name of the file.kar", bytes);
    SongFiles::Kar(path).read(None).unwrap()
}

/// The texts of the last track, each with its tick.
fn words(bytes: &[u8]) -> Vec<(u32, String)> {
    let smf = Smf::parse(bytes).unwrap();
    let mut tick = 0;
    let mut words = Vec::new();
    for event in smf.tracks.last().unwrap() {
        tick += event.delta.as_int();
        if let TrackEventKind::Meta(MetaMessage::Text(text)) = event.kind {
            words.push((tick, String::from_utf8(text.to_vec()).unwrap()));
        }
    }
    words
}

/// The events of every track, each with its tick.
fn events(bytes: &[u8]) -> Vec<Vec<(u32, TrackEventKind<'_>)>> {
    let tracks = Smf::parse(bytes).unwrap().tracks;
    let with_ticks = tracks.into_iter().map(|track| {
        let mut tick = 0;
        let events = track.into_iter().map(|event| {
            tick += event.delta.as_int();
            (tick, event.kind)
        });
        events.collect()
    });
    with_ticks.collect()
}

#[test]
fn the_words_go_into_a_track_of_their_own() {
    let lyrics = [
        line(&[(100, "สวัส"), (300, "ดี ")]),
        line(&[(600, "la "), (700, "la")]),
    ];
    let bytes = save(&file(1, QUARTER, &[NOTE]), &lyrics).unwrap();
    let expected = [
        (0, "@KMIDI KARAOKE FILE"),
        (0, "@V0100"),
        (0, "@LTHAI"),
        (0, "@Tเพลง"),
        (0, "@Tนักร้อง"),
        (100, "\\สวัส"),
        (300, "ดี"),
        (600, "/la "),
        (700, "la"),
    ];
    assert_eq!(words(&bytes), expected.map(|(at, text)| (at, text.into())));
    let tracks = events(&bytes);
    assert_eq!(tracks.len(), 2);
    let name = TrackEventKind::Meta(MetaMessage::TrackName(b"Words"));
    assert_eq!(tracks[1][0], (0, name));

    let song = read(&bytes);
    assert_eq!(song.title, "เพลง");
    assert_eq!(song.artist.as_deref(), Some("นักร้อง"));
    assert_eq!(song.encoding, Encoding::Utf8);
    assert_eq!(lines(&song)[0][3], ("ดี", 300));
}

#[test]
fn what_nobody_knows_is_left_out() {
    let folder = Folder::new();
    let bytes = file(1, QUARTER, &[NOTE]);
    let length = length_of(&bytes);
    let music = folder.add("music.mid", &bytes);
    let new = NewKar {
        title: " \n",
        artist: None,
        language: None,
        lyrics: &[line(&[(1, "la")])],
    };
    let path = folder.0.join("My song.kar");
    new.save(&music, length, &path).unwrap();
    let texts = words(&fs::read(&path).unwrap());
    let texts: Vec<_> = texts.iter().map(|(_, text)| text.as_str()).collect();
    // Without a title the artist would be taken for one, so there is always a title.
    let expected = ["@KMIDI KARAOKE FILE", "@V0100", "@TMy song", "\\la"];
    assert_eq!(texts, expected);

    let path = folder.0.join("English.kar");
    let language = Some(Language::English);
    let new = NewKar { language, ..new };
    new.save(&music, length, &path).unwrap();
    assert_eq!(words(&fs::read(&path).unwrap())[2].1, "@LENGL");
}

#[test]
fn everything_but_the_old_words_stays() {
    let music: &[(u32, &[u8])] = &[
        (0, b"\xFF\x03\x05Piano"),
        (0, b"\xFF\x02\x02me"),
        (0, b"\xFF\x01\x07comment"),
        (0, b"\xFF\x01\x05@Told"),
        (0, b"\xFF\x51\x03\x0F\x42\x40"),
        (0, b"\xFF\x58\x04\x03\x02\x18\x08"),
        (0, b"\xFF\x59\x02\xFE\x01"),
        (0, b"\xF0\x05\x7E\x7F\x09\x01\xF7"),
        (5, &[0xC0, 12]),
        (5, &[0x90, 60, 100]),
        (5, b"\xFF\x05\x03old"),
        (5, &[0xA0, 60, 3]),
        (5, &[0xD0, 4]),
        (5, b"\xFF\x01\x03old"),
        (5, &[0xE0, 1, 65]),
        (5, b"\xFF\x06\x06Chorus"),
        (5, b"\xFF\x7F\x02\x43\x01"),
        (900, &[0x80, 60, 7]),
        (400, END),
    ];
    let old: &[(u32, &[u8])] = &[
        (0, b"\xFF\x03\x05Words"),
        (0, b"\xFF\x01\x03old"),
        (7, b"\xFF\x01\x03old"),
        (0, END),
    ];
    let notes_too: &[(u32, &[u8])] = &[
        (0, b"\xFF\x03\x06words "),
        (0, b"\xFF\x01\x03old"),
        (3, &[0x91, 60, 100]),
        (3, &[0x81, 60, 0]),
        (0, END),
    ];
    let empty: &[(u32, &[u8])] = &[(0, END)];
    let before = file(1, QUARTER, &[music, old, notes_too, empty]);
    let after = save(&before, &[line(&[(20, "new")])]).unwrap();

    let mut expected = events(&before);
    let is_old = |kind: &TrackEventKind| {
        matches!(
            kind,
            TrackEventKind::Meta(
                MetaMessage::Lyric(_)
                    | MetaMessage::Text(b"old" | b"@Told")
                    | MetaMessage::TrackName(b"Words" | b"words ")
            )
        )
    };
    for track in &mut expected {
        track.retain(|(_, kind)| !is_old(kind));
    }
    // Nothing is left of the old track with the words.
    expected.remove(1);
    let mut found = events(&after);
    found.pop();
    assert_eq!(found, expected);
    // Saving it again changes nothing.
    assert_eq!(save(&after, &read(&after).lyrics), Ok(after));
}

#[test]
fn a_file_with_one_track_gets_a_second_one() {
    let bytes = save(&file(0, 96, &[NOTE]), &[line(&[(20, "la")])]).unwrap();
    let smf = Smf::parse(&bytes).unwrap();
    assert_eq!((smf.header.format, smf.tracks.len()), (Format::Parallel, 2));
}

#[test]
fn a_track_without_old_words_keeps_its_bytes() {
    // Its distances are written longer than they have to be, which the writer does not do itself.
    let music = file(1, QUARTER, &[NOTE]);
    let (_, track) = music.split_at(HEADER);
    let bytes = save(&music, &[line(&[(20, "la")])]).unwrap();
    assert!(bytes.windows(track.len()).any(|part| part == track));
}

#[test]
fn a_track_without_its_end_mark_gets_one() {
    let bytes = save(&file(1, QUARTER, &[&NOTE[..2]]), &[line(&[(20, "la")])]).unwrap();
    let end = TrackEventKind::Meta(MetaMessage::EndOfTrack);
    assert_eq!(events(&bytes)[0].last(), Some(&(9_000, end)));
}

#[test]
fn times_stay_through_tempo_changes() {
    // Ticks that take no whole number of nanoseconds, a stop of the time and a very slow part.
    let tempo: &[(u32, &[u8])] = &[
        (0, b"\xFF\x51\x03\x07\xA1\x23"),
        (100, b"\xFF\x51\x03\x00\x00\x00"),
        (100, b"\xFF\x51\x03\x00\x00\x01"),
        (100, b"\xFF\x51\x03\xFF\xFF\xFF"),
        (100, b"\xFF\x51\x03\x01\x02\x03"),
        (0, END),
    ];
    let music = |texts: &[(u32, &[u8])]| file(1, 7_919, &[tempo, NOTE, texts]);
    let mut texts: Vec<(u32, &[u8])> = vec![(1, b"\xFF\x05\x01a"); 600];
    texts.push((0, END));
    let song = read(&music(&texts));
    assert_eq!(
        song.lyrics
            .iter()
            .map(|l| l.characters().len())
            .sum::<usize>(),
        600
    );
    let again = read(&save(&music(&[]), &song.lyrics).unwrap());
    assert_eq!(again.lyrics, song.lyrics);
    assert_eq!(again.music, song.music);
}

/// The tempo behind an offset is heard, also when the offset cannot be read.
#[test]
fn a_word_is_read_back_at_its_time_when_an_offset_is_damaged() {
    let offsets: [&[u8]; 4] = [
        // The last one that `midly` takes, and one more: of the frames, then of the hours.
        b"\xFF\x54\x05\x40\0\0\x1C\0",
        b"\xFF\x54\x05\x40\0\0\x1D\0",
        b"\xFF\x54\x05\x17\0\0\0\0",
        b"\xFF\x54\x05\x18\0\0\0\0",
    ];
    let tick = 60_000 * 480 / 1_000;
    for offset in offsets {
        let tempo: &[(u32, &[u8])] = &[(0, offset), (0, b"\xFF\x51\x03\x0F\x42\x40"), (0, END)];
        let music = file(1, 480, &[tempo, NOTE]);
        let lyrics = [line(&[(60_000, "la")])];
        let saved = save(&music, &lyrics).unwrap();
        assert_eq!(words(&saved).last(), Some(&(tick, "\\la".into())));
        let song = read(&saved);
        assert_eq!(lines(&song), [[("l", 60_000), ("a", 60_000)]]);
        assert_eq!(song.music, Music::from_midi(&music).unwrap());
        // Correcting the song moves nothing either.
        assert_eq!(save(&saved, &song.lyrics), Ok(saved));
    }
}

#[test]
fn a_time_between_two_ticks_takes_the_nearest() {
    // A tick is 10 ms.
    let music = file(1, 50, &[NOTE]);
    let lyrics = [line(&[(14, "a"), (15, "b"), (26, "c"), (30, "d")])];
    let ticks: Vec<_> = words(&save(&music, &lyrics).unwrap())
        .into_iter()
        .filter(|(_, text)| !text.starts_with('@'))
        .map(|(tick, _)| tick)
        .collect();
    assert_eq!(ticks, [1, 2, 3, 3]);
}

#[test]
fn marks_in_the_words_are_not_taken_for_line_breaks() {
    let lyrics = [
        line(&[(10, "/a"), (20, "/b"), (30, "\\c"), (40, "@d"), (50, "e/")]),
        line(&[(60, "@f")]),
        line(&[(70, "\\"), (80, "/")]),
    ];
    let song = read(&save(&file(1, QUARTER, &[NOTE]), &lyrics).unwrap());
    let found = song.lyrics.iter().map(LyricLine::text);
    assert_eq!(found.collect::<Vec<_>>(), ["/a/b\\c@de/", "@f", "\\/"]);
    for (found, line) in song.lyrics.iter().zip(&lyrics) {
        assert_eq!(found.characters(), line.characters());
    }
}

#[test]
fn a_line_that_goes_back_in_time_waits_for_the_one_before() {
    let lyrics = [line(&[(50, "a")]), line(&[(20, "b"), (70, "c")])];
    let song = read(&save(&file(1, QUARTER, &[NOTE]), &lyrics).unwrap());
    assert_eq!(lines(&song), [vec![("a", 50)], vec![("b", 50), ("c", 70)]]);
}

/// The kinds of songs in `docs/formats.md`.
#[test]
fn every_kind_of_song_reads_back_the_same() {
    let thai = crate::test_files::windows_874("น้ำใจ");
    let words: &[Text] = &[
        (0, TRACK_NAME, b"Words"),
        (0, TEXT, b"@TOld"),
        (0, TEXT, b"\\from the "),
        (1, TEXT, b"start"),
        (700, TEXT, &thai),
        (900, TEXT, b"/la la"),
    ];
    let unnamed: &[Text] = &[(0, TEXT, b"by me"), (5, TEXT, b"\\la"), (9, TEXT, b"la")];
    let lyric: &[Text] = &[
        (3, LYRIC, b"la\r"),
        (9, LYRIC, b"la\nlo"),
        (12, LYRIC, b"/x"),
    ];
    let mixed = [lyric, &[(20, TEXT, b"Solo")]].concat();
    let folder = Folder::new();
    let mut songs: Vec<_> = [
        &[words][..],
        &[unnamed],
        &[lyric],
        &[&mixed],
        // A song for two singers.
        &[lyric, lyric],
        &[words, words, lyric],
    ]
    .iter()
    .enumerate()
    .map(|(n, tracks)| folder.add(&format!("{n}.kar"), &song(QUARTER, tracks)))
    .collect();
    folder.add("1001.lyr", "ชื่อ\r\nคน\r\nC\r\n\r\nก็ /@\r\n\r\nข".as_bytes());
    folder.add("1001.cur", &cur(&[0, 1, 2, 5, 9, 11, 12, 12, 30, 40]));
    songs.push(folder.add("1001.mid", &song(QUARTER, &[])));

    for path in songs {
        let read = |path: &Path| SongFiles::find(path).unwrap().read(None).unwrap();
        let old = read(&path);
        let new = NewKar {
            title: &old.title,
            artist: old.artist.as_deref(),
            language: None,
            lyrics: &old.lyrics,
        };
        let saved = path.with_extension("new.kar");
        new.save(&path, old.music.duration(), &saved).unwrap();
        let new = read(&saved);
        assert_eq!(
            (new.title.as_str(), &new.artist),
            (&*old.title, &old.artist)
        );
        assert_eq!(new.encoding, Encoding::Utf8);
        assert_eq!(new.music, old.music);
        assert_eq!(lines(&new), lines(&old), "{path:?}");
    }
}

#[test]
fn a_file_that_is_there_stays_as_it_is() {
    let folder = Folder::new();
    let music = folder.add("song.kar", &song(QUARTER, &[&[(1, TEXT, b"old")]]));
    let before = fs::read(&music).unwrap();
    let new = NewKar {
        title: "New",
        artist: None,
        language: None,
        lyrics: &[line(&[(1, "new")])],
    };
    let error = new.save(&music, length_of(&before), &music).unwrap_err();
    assert_eq!(error.path, music);
    let there = Problem::Unreadable(io::ErrorKind::AlreadyExists);
    assert_eq!(error.problem, there);
    assert_eq!(fs::read(&music).unwrap(), before);
}

#[test]
fn a_song_that_would_not_open_is_not_saved() {
    let folder = Folder::new();
    let music = folder.add("music.mid", &file(1, QUARTER, &[NOTE]));
    let broken = folder.add("broken.mid", &file(1, QUARTER, &[&[(0, END)]]));
    let path = folder.0.join("new.kar");
    let long = "ก".repeat(100);
    let long = vec![line(&[(1, &long)]); 1_000];
    let too_late = [LyricLine::new([(Duration::MAX, "la")]).unwrap()];
    let words = [line(&[(1, "la")])];
    let length = length_of(&fs::read(&music).unwrap());
    let no_notes = Problem::Midi(MidiError::NoNotes);
    for (music, lyrics, file, problem) in [
        (&music, &[][..], &path, Problem::NoLyrics),
        // Words that are all on the first tick are comments to other players.
        (&music, &[line(&[(0, "la")])], &path, Problem::NoLyrics),
        (&music, &long, &path, Problem::TooLarge),
        (&music, &too_late, &path, Problem::Midi(MidiError::TooLong)),
        (&broken, &words, &broken, no_notes),
    ] {
        let new = NewKar {
            title: "",
            artist: None,
            language: None,
            lyrics,
        };
        let error = new.save(music, length, &path).unwrap_err();
        assert_eq!((&error.path, error.problem), (file, problem));
        assert!(!path.exists());
    }
}

#[test]
fn words_do_not_go_onto_music_of_another_length() {
    let folder = Folder::new();
    let bytes = file(1, QUARTER, &[NOTE]);
    let music = folder.add("music.mid", &bytes);
    let path = folder.0.join("new.kar");
    let new = NewKar {
        title: "",
        artist: None,
        language: None,
        lyrics: &[line(&[(1, "la")])],
    };
    let length = length_of(&bytes);
    for other in [length - ms(1), length + ms(1)] {
        let error = new.save(&music, other, &path).unwrap_err();
        assert_eq!(
            (error.path, error.problem),
            (music.clone(), Problem::OtherMusic)
        );
        assert!(!path.exists());
    }
    new.save(&music, length, &path).unwrap();
}

#[test]
fn the_name_of_a_file_works_on_every_system() {
    for (title, artist, expected) in [
        ("เพลง", None, "เพลง.kar"),
        ("เพลง", Some("นักร้อง"), "นักร้อง - เพลง.kar"),
        ("a/b\\c:d*e?f\"g<h>i|j", None, "a_b_c_d_e_f_g_h_i_j.kar"),
        ("../..", Some(" "), "_.kar"),
        (" .hidden. ", None, "hidden.kar"),
        ("con", None, "_con.kar"),
        ("Lpt1.x", None, "_Lpt1.x.kar"),
        ("Con", Some("Nul"), "Nul - Con.kar"),
        ("Control", None, "Control.kar"),
        ("...", None, "_.kar"),
        ("", None, "_.kar"),
    ] {
        assert_eq!(file_name(title, artist), expected, "{title}");
    }
    let most = "a".repeat(200);
    assert_eq!(file_name(&format!("{most}b"), None), format!("{most}.kar"));
    // It is cut at a whole character: this one has 9 bytes.
    assert_eq!(
        file_name(&"ที่".repeat(60), None),
        format!("{}.kar", "ที่".repeat(22))
    );
}

#[test]
fn only_thai_is_known_by_its_letters() {
    assert_eq!(Language::of("la la รัก"), Some(Language::Thai));
    assert_eq!(Language::of("la la 24/7"), None);
}

#[test]
fn a_file_without_a_title_has_no_artist_either() {
    let new = NewKar {
        title: " ",
        artist: Some("Somebody"),
        language: None,
        lyrics: &[line(&[(1, "la")])],
    };
    let bytes = new.bytes(&file(1, QUARTER, &[NOTE])).unwrap();
    let texts: Vec<_> = words(&bytes).into_iter().map(|(_, text)| text).collect();
    assert_eq!(texts, ["@KMIDI KARAOKE FILE", "@V0100", "\\la"]);
    let song = read(&bytes);
    assert_eq!((&*song.title, song.artist), ("name of the file", None));
    let no_music = new.bytes(b"no music").unwrap_err();
    assert!(matches!(no_music, Problem::Midi(_)));
}

#[test]
fn music_has_up_to_4_mb() {
    let new = NewKar {
        title: "",
        artist: None,
        language: None,
        lyrics: &[line(&[(1, "la")])],
    };
    let mut midi = file(1, QUARTER, &[NOTE]);
    // What follows the last track does not matter.
    midi.resize(4 * 1024 * 1024, 0);
    assert!(new.bytes(&midi).is_ok());
    midi.push(0);
    assert_eq!(new.bytes(&midi), Err(Problem::TooLarge));
}
