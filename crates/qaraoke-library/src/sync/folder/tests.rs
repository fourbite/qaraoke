use std::sync::atomic::{AtomicU32, Ordering};

use flate2::{Compression, write::GzEncoder};

use super::*;

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("qaraoke-sync-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn names(&self) -> Vec<String> {
        let names = fs::read_dir(&self.0).unwrap();
        let mut names: Vec<_> = names
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn some(number: u64) -> Shared {
    Shared {
        gone_names: [number].into(),
        ..Shared::default()
    }
}

/// No notices are known.
const NONE: BTreeSet<u32> = BTreeSet::new();

const NOT_OURS: [&str; 12] = [
    // Not next to the same one in small letters: macOS and Windows take the two for one file.
    "Qaraoke 7F3A91C3.sync",
    "Qaraoke 7f3a91c.sync",
    "Qaraoke 7f3a91c2a.sync",
    "Qaraoke 7f3a91c2.syn",
    "Qaraoke 7f3a91c2.sync.txt",
    "Qaraoke 2026-12-31.json",
    "Qaraoke deleted.sync",
    "My Qaraoke 7f3a91c2.sync",
    "Moon.kar",
    // Somebody wrote a date there.
    "Qaraoke 20261231.sync",
    "Qaraoke 20261231 my party.sync",
    "Qaraoke deleted 20261231.sync",
];

/// What services make of our files.
const SET_ASIDE: [&str; 5] = [
    "Qaraoke 7f3a91c2 (conflicted copy).sync",
    "Qaraoke 7f3a91c2.sync-conflict-20261231-101112-ABCDEFG.sync",
    "Qaraoke 7f3a91c2 2.sync",
    "Qaraoke 7f3a91c2.sync.part",
    ".Qaraoke 7f3a91c2.sync.icloud",
];

#[test]
fn a_file_is_ours_by_its_name() {
    assert_eq!(
        Kind::of("Qaraoke 7f3a91c2.sync"),
        Some(Kind::Known(0x7f3a_91c2))
    );
    let notice = Kind::of("Qaraoke deleted 000000ff.sync");
    assert_eq!(notice, Some(Kind::Notice(255)));
    // Nobody has to load it from the cloud.
    let notice = Kind::of(".Qaraoke deleted 000000ff.sync.icloud");
    assert_eq!(notice, Some(Kind::Notice(255)));
    for name in NOT_OURS {
        assert_eq!(Kind::of(name), None, "{name}");
    }
    for name in SET_ASIDE {
        assert_eq!(Kind::of(name), Some(Kind::Other(0x7f3a_91c2)), "{name}");
    }
    // Eight bytes that end in the middle of a letter.
    assert_eq!(Kind::of("Qaraoke กขค.sync"), None);
}

#[test]
fn what_is_written_is_found_and_the_rest_is_left_alone_with_a_reason() {
    let folder = Folder::new();
    write(&folder.0, 0xa2, &NONE, &some(2).to_bytes(vec![]).unwrap()).unwrap();
    write(&folder.0, 0xa1, &NONE, b"old").unwrap();
    write(&folder.0, 0xa1, &NONE, &some(1).to_bytes(vec![]).unwrap()).unwrap();
    assert_eq!(
        folder.names(),
        ["Qaraoke 000000a1.sync", "Qaraoke 000000a2.sync"]
    );
    let found = look(&folder.0).unwrap();
    assert_eq!(found.computers, [(0xa1, some(1)), (0xa2, some(2))]);
    assert!(found.troubles.is_empty() && found.notices.is_empty());

    write(&folder.0, 0xa3, &NONE, b"broken").unwrap();
    let huge = File::create(folder.0.join("Qaraoke 000000a4.sync")).unwrap();
    huge.set_len(LONGEST + 1).unwrap();
    fs::create_dir(folder.0.join("Qaraoke 000000a5.sync")).unwrap();
    fs::write(folder.0.join("Qaraoke deleted 000000a9.sync"), "").unwrap();
    fs::write(folder.0.join(SET_ASIDE[4]), "").unwrap();
    fs::write(folder.0.join(SET_ASIDE[0]), "").unwrap();
    let mut found = look(&folder.0).unwrap();
    assert_eq!(found.computers.len(), 2);
    assert_eq!(found.notices, [0xa9].into());
    assert_eq!(notices(&folder.0).unwrap(), [0xa9].into());
    found.troubles.sort_by_key(|trouble| format!("{trouble:?}"));
    let [away, broken, too_large] = [
        SyncTrouble::Away,
        SyncTrouble::Broken,
        SyncTrouble::TooLarge,
    ];
    assert_eq!(found.troubles, [away, broken, broken, too_large]);
}

#[test]
fn a_folder_that_is_not_there_is_an_error_and_is_not_made() {
    let folder = Folder::new();
    let none = folder.0.join("none");
    assert!(look(&none).is_err() && notices(&none).is_err());
    assert!(write(&none, 0xa1, &NONE, b"").is_err() && remove(&none, 0xa1).is_err());
    assert!(delete_everything(&none, 0xa1, b"").is_err());
    assert!(!none.exists());
}

#[test]
fn a_file_that_never_comes_holds_up_none_of_the_others() {
    let folder = Folder::new();
    for id in 0xa1..0xa4 {
        write(&folder.0, id, &NONE, b"").unwrap();
    }
    let found = look_for(&folder.0, Duration::from_millis(300), |path, _| {
        if path.ends_with("Qaraoke 000000a1.sync") {
            thread::sleep(Duration::from_secs(60));
        }
        Shared::default().to_bytes(vec![])
    });
    let found = found.unwrap();
    let ids: Vec<_> = found.computers.iter().map(|(id, _)| *id).collect();
    assert_eq!(
        (ids, found.troubles),
        (vec![0xa2, 0xa3], vec![SyncTrouble::Away])
    );
}

#[test]
fn only_so_many_files_are_read() {
    let folder = Folder::new();
    for id in (0xa00..).take(MOST_FILES + 1) {
        write(&folder.0, id, &NONE, b"").unwrap();
    }
    let read = |_: &Path, _: &AtomicU64| Shared::default().to_bytes(vec![]);
    let found = look_for(&folder.0, PATIENCE, read).unwrap();
    assert_eq!(found.computers.len(), MOST_FILES);
    assert_eq!(found.troubles, [SyncTrouble::TooLarge]);
}

#[test]
fn a_file_that_cannot_be_put_there_leaves_nothing_behind() {
    let folder = Folder::new();
    let place = folder.0.join("Qaraoke 000000a1.sync");
    fs::create_dir(&place).unwrap();
    fs::write(place.join("a file"), "").unwrap();
    assert!(write(&folder.0, 0xa1, &NONE, b"new").is_err());
    assert_eq!(folder.names(), ["Qaraoke 000000a1.sync"]);
}

#[test]
fn deleting_takes_our_files_and_no_other() {
    let folder = Folder::new();
    let fill = || {
        for name in NOT_OURS.iter().chain(&SET_ASIDE) {
            fs::write(folder.0.join(name), name).unwrap();
        }
        fs::write(folder.0.join("Qaraoke 7f3a91c2.sync"), "one").unwrap();
        write(&folder.0, 0xa2, &NONE, b"two").unwrap();
    };
    let mut others = NOT_OURS.map(str::to_owned).to_vec();
    others.sort();
    fill();
    remove(&folder.0, 0x7f3a_91c2).unwrap();
    assert!(folder.names().contains(&"Qaraoke 000000a2.sync".to_owned()));
    assert!(SET_ASIDE.iter().all(|name| !folder.0.join(name).exists()));

    fill();
    delete_everything(&folder.0, 0xa7, b"about").unwrap();
    delete_everything(&folder.0, 0xa8, b"about").unwrap();
    let names = folder.names();
    let ours: Vec<_> = names.iter().filter(|name| !others.contains(name)).collect();
    assert_eq!(ours, ["Qaraoke deleted 000000a8.sync"]);
    for name in &NOT_OURS {
        assert_eq!(fs::read_to_string(folder.0.join(name)).unwrap(), *name);
    }
}

#[test]
fn a_file_that_cannot_be_deleted_is_told_and_the_others_go() {
    let folder = Folder::new();
    // Nobody can delete this one as a file.
    fs::create_dir(folder.0.join("Qaraoke 000000a1.sync")).unwrap();
    write(&folder.0, 0xa2, &NONE, b"two").unwrap();
    write(&folder.0, 0xa3, &NONE, b"three").unwrap();
    assert!(delete_everything(&folder.0, 0xa7, b"about").is_err());
    let left = ["Qaraoke 000000a1.sync", "Qaraoke deleted 000000a7.sync"];
    assert_eq!(folder.names(), left);
}

/// The place of a drive that is away, or another drive under the same name.
#[test]
fn a_file_is_gone_only_from_a_folder_with_something_of_ours() {
    let folder = Folder::new();
    assert!(remove(&folder.0, 0xa1).is_err());
    fs::write(folder.0.join("Letter.txt"), "").unwrap();
    assert!(remove(&folder.0, 0xa1).is_err());
    write(&folder.0, 0xa2, &NONE, b"two").unwrap();
    remove(&folder.0, 0xa1).unwrap();
    assert_eq!(folder.names(), ["Letter.txt", "Qaraoke 000000a2.sync"]);
}

#[test]
fn a_file_that_somebody_else_deletes_just_now_is_no_problem() {
    let folder = Folder::new();
    write(&folder.0, 0xa1, &NONE, b"one").unwrap();
    let is_it = |_| fs::remove_file(folder.0.join("Qaraoke 000000a1.sync")).is_ok();
    remove_all(&folder.0, is_it).unwrap();
    assert!(folder.names().is_empty());
}

#[test]
fn only_a_file_that_is_still_on_its_way_is_away() {
    let folder = Folder::new();
    for name in &SET_ASIDE[..4] {
        fs::write(folder.0.join(name), "").unwrap();
    }
    assert_eq!(look(&folder.0).unwrap().troubles, []);
    fs::write(folder.0.join(SET_ASIDE[4]), "").unwrap();
    assert_eq!(look(&folder.0).unwrap().troubles, [SyncTrouble::Away]);
}

#[test]
fn the_longest_file_is_still_read() {
    let folder = Folder::new();
    let path = folder.0.join("Qaraoke 000000a1.sync");
    File::create(&path).unwrap().set_len(LONGEST).unwrap();
    let bytes = read(&path, &AtomicU64::new(LONGEST_TOGETHER)).unwrap();
    assert_eq!(bytes.len() as u64, LONGEST);
}

#[test]
fn many_large_files_do_not_take_all_memory() {
    let folder = Folder::new();
    for id in 0xa0..0xa5 {
        write(&folder.0, id, &NONE, b"").unwrap();
    }
    // Each is as large as one may be, and there is room for three.
    let read = |_: &Path, _: &AtomicU64| {
        let mut packed = GzEncoder::new(Vec::new(), Compression::fast());
        let mut text = br#"{"format": 9}"#.to_vec();
        text.resize(LONGEST as usize, b' ');
        packed.write_all(&text).unwrap();
        Ok(packed.finish().unwrap())
    };
    let found = look_for(&folder.0, PATIENCE, read).unwrap();
    let count = |trouble| {
        let same = found.troubles.iter().filter(|one| **one == trouble);
        same.count()
    };
    let troubles = [SyncTrouble::Newer, SyncTrouble::TooLarge];
    assert_eq!(troubles.map(count), [3, 2]);
}

/// Somebody else who has the folder can put a link there.
#[cfg(unix)]
#[test]
fn a_link_under_our_name_leads_nowhere() {
    let folder = Folder::new();
    let letter = folder.0.join("Letter.txt");
    fs::write(&letter, "to somebody").unwrap();
    for name in ["Qaraoke 000000a1.sync.part", "Qaraoke 000000a1.sync"] {
        std::os::unix::fs::symlink(&letter, folder.0.join(name)).unwrap();
    }
    write(&folder.0, 0xa1, &NONE, b"new").unwrap();
    assert_eq!(fs::read_to_string(&letter).unwrap(), "to somebody");
    let file = folder.0.join("Qaraoke 000000a1.sync");
    assert_eq!(fs::read(file).unwrap(), b"new");
}

#[test]
fn files_take_their_room_before_they_are_read() {
    let folder = Folder::new();
    let path = folder.0.join("Qaraoke 000000a1.sync");
    fs::write(&path, "12345").unwrap();
    let room = AtomicU64::new(9);
    assert_eq!(read(&path, &room), Ok(b"12345".to_vec()));
    assert_eq!(read(&path, &room), Err(SyncTrouble::TooLarge));
    assert_eq!(room.into_inner(), 4);
}

/// A write can be slow, and somebody stops or deletes everything meanwhile.
#[test]
fn a_late_write_brings_nothing_back() {
    let folder = Folder::new();
    for id in 0xa1..0xa4 {
        write(&folder.0, id, &NONE, b"").unwrap();
    }
    remove(&folder.0, 0xa1).unwrap();
    write(&folder.0, 0xa1, &NONE, b"late").unwrap();
    let left = ["Qaraoke 000000a2.sync", "Qaraoke 000000a3.sync"];
    assert_eq!(folder.names(), left);
    delete_everything(&folder.0, 0xa9, b"").unwrap();
    write(&folder.0, 0xa2, &NONE, b"late").unwrap();
    assert_eq!(folder.names(), ["Qaraoke deleted 000000a9.sync"]);
    // Somebody who chose the folder after that knows of the notice.
    write(&folder.0, 0xa4, &[0xa9].into(), b"new").unwrap();
    assert_eq!(folder.names().len(), 2);
}
