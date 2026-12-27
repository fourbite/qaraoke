//! The first start, before there is any song.

use super::*;

const DEMO: &str = "Auld Lang Syne";

/// The app as somebody has it who just installed it, with sound.
fn first_run() -> Party {
    let folder = two_songs();
    let sound_font = folder.sound_font();
    let mut party = Party::start(folder, Some(sound_font), Arc::default());
    party.wait_until(|party| party.empty_list_text() == Some(words::NO_SONGS));
    party
}

#[test]
fn one_key_sings_the_demo_song() {
    for key in ["enter".to_owned(), command("enter")] {
        let mut party = first_run();
        party.press(&key);
        party.wait_until(Party::is_on_stage);
        assert_eq!(party.song_on().as_deref(), Some(DEMO));
        assert!(party.listen(ms(3000)).iter().any(|sample| *sample != 0.));
        assert_eq!(party.position(), ms(3000));
    }
}
